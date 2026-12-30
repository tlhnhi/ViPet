//! What the running Claude Code sessions are doing, and what of it is news for the user.
//!
//! Claude Code keeps a small status file for each session. Its format is not documented, so
//! anything unexpected in one only means that this session is not watched.

use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::fmt;

// Seconds.
/// A session that worked for less than this is done before the user has looked away.
const WORTH_TELLING: f32 = 30.0;
/// It must be done for this long, because it may only pause between two steps.
const DONE_FOR: f32 = 3.0;
/// It must wait for this long, because the user may be answering already.
const WAITING_FOR: f32 = 10.0;
/// Longer between two looks means that the computer slept.
const LONGEST_LOOK: f32 = 10.0;
const DAY: f32 = 86_400.0;
/// Longer names are cut before anyone measures them.
const LONGEST_NAME: usize = 100;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Busy,
    /// For a permission or an answer.
    Waiting,
    Idle,
}

/// What a status file says.
#[derive(Clone, PartialEq, Debug)]
pub struct Session {
    pub status: Status,
    /// The name of the folder that it works in.
    pub project: String,
    /// When its process started, in the units of Windows, to tell it from a later one with the same number.
    pub process_start: Option<u64>,
    /// When this status began, in milliseconds since 1970.
    since: Option<f64>,
}

impl Session {
    /// `None` if this is not a status file as we know it, or only half of one.
    pub fn read(text: &str) -> Option<Self> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct File {
            status: Status,
            #[serde(default)]
            cwd: String,
            // Of any type, so that a change of these alone costs nothing but them.
            #[serde(default)]
            status_updated_at: Value,
            #[serde(default)]
            proc_start: Value,
        }
        let file: File = serde_json::from_str(text).ok()?;
        let folder = file.cwd.trim_end_matches(['/', '\\']);
        let name = folder.rsplit(['/', '\\']).next().unwrap_or_default();
        let project: String = name.chars().filter(|&c| is_plain(c)).take(LONGEST_NAME).collect();
        let project = if project.trim().is_empty() { "Claude Code".into() } else { project };
        let process_start = file.proc_start.as_str().and_then(|start| start.parse().ok());
        Some(Self { status: file.status, project, process_start, since: file.status_updated_at.as_f64() })
    }
}

/// Not something that hides or reorders the text around it.
fn is_plain(c: char) -> bool {
    !c.is_control() && !matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}')
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason {
    Done,
    Waiting,
}

/// What the bird tells the user in one go.
#[derive(Clone, PartialEq, Debug)]
pub struct News {
    pub reason: Reason,
    /// Newest first, and at least one. The numbers are those that `Watch::look` got.
    sessions: Vec<(u32, String)>,
    /// How long the newest one worked, in seconds.
    worked: f32,
}

impl News {
    pub fn tag(&self) -> String {
        match (self.reason, self.sessions.len()) {
            (Reason::Done, 1) => "DONE".into(),
            (Reason::Done, n) => format!("{n} DONE"),
            (Reason::Waiting, 1) => "NEEDS YOU".into(),
            (Reason::Waiting, n) => format!("{n} NEED YOU"),
        }
    }

    pub fn project(&self) -> &str {
        &self.sessions[0].1
    }

    pub fn detail(&self) -> String {
        let others: Vec<_> = self.sessions[1..].iter().map(|(_, project)| project.as_str()).collect();
        match self.reason {
            _ if !others.is_empty() => format!("+ {}", others.join(", ")),
            Reason::Done => format!("Claude worked {}", duration(self.worked)),
            Reason::Waiting => "Claude is waiting".into(),
        }
    }
}

/// In one line, for screen readers.
impl fmt::Display for News {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}: {}. {}", self.tag(), self.project(), self.detail())
    }
}

fn duration(seconds: f32) -> String {
    let minutes = (seconds / 60.0).round() as u32;
    match minutes {
        _ if seconds < 60.0 => format!("{} s", seconds as u32),
        ..120 => format!("{minutes} min"),
        _ => format!("{} h {} min", minutes / 60, minutes % 60),
    }
}

struct Seen {
    session: Session,
    /// Seconds with this status.
    steady: f32,
    /// Seconds of work since the user last had their turn.
    worked: f32,
    /// The user knows about this status, or does not need to.
    told: bool,
}

impl Seen {
    fn new(session: Session, first_look: bool, now: f64) -> Self {
        let started = session.since.map_or(0.0, |since| ((now - since) / 1000.0) as f32).clamp(0.0, DAY);
        let worked = if session.status == Status::Busy { started } else { 0.0 };
        Self { told: first_look, session, steady: 0.0, worked }
    }

    fn update(&mut self, session: Session, dt: f32, now: f64) {
        // The same status with a new beginning: there was another one between two looks.
        let is_new = self.session.status != session.status
            || self.session.since.zip(session.since).is_some_and(|(old, new)| old != new);
        // How much of the time since the last look belongs to the old status, and how much to the new one.
        let (before, after) = match session.since {
            _ if !is_new => (dt, 0.0),
            Some(since) => {
                let after = (((now - since) / 1000.0) as f32).clamp(0.0, dt);
                (dt - after, after)
            }
            None => (0.0, 0.0),
        };
        self.pass(before);
        if is_new {
            if self.session.status == Status::Idle && self.steady >= DONE_FOR {
                self.worked = 0.0;
            }
            self.steady = 0.0;
            self.told = false;
        }
        self.session = session;
        self.pass(after);
    }

    fn pass(&mut self, seconds: f32) {
        self.steady += seconds;
        if self.session.status == Status::Busy {
            self.worked += seconds;
        }
    }

    fn news(&self) -> Option<Reason> {
        match self.session.status {
            _ if self.told => None,
            Status::Idle if self.steady >= DONE_FOR && self.worked >= WORTH_TELLING => Some(Reason::Done),
            Status::Waiting if self.steady >= WAITING_FOR => Some(Reason::Waiting),
            _ => None,
        }
    }
}

/// Remembers what the sessions did, to notice when one finishes or needs the user.
#[derive(Default)]
pub struct Watch {
    /// `None` before the first look: what happened before it is no news.
    seen: Option<HashMap<u32, Seen>>,
}

impl Watch {
    /// Takes every session that there is now, each with its own number, or `None` for one that could
    /// not be read this time. `dt` is the seconds since the last look, `now` milliseconds since 1970.
    pub fn look(&mut self, sessions: Vec<(u32, Option<Session>)>, dt: f32, now: f64) {
        let first_look = self.seen.is_none();
        let seen = self.seen.get_or_insert_default();
        seen.retain(|id, _| sessions.iter().any(|(other, _)| other == id));
        for (id, session) in sessions {
            let Some(session) = session else {
                continue;
            };
            match seen.get_mut(&id) {
                Some(known) => known.update(session, dt.min(LONGEST_LOOK), now),
                None => {
                    seen.insert(id, Seen::new(session, first_look, now));
                }
            }
        }
    }

    /// What the user does not know yet. Sessions that need the user go first.
    pub fn news(&self) -> Option<News> {
        [Reason::Waiting, Reason::Done].into_iter().find_map(|reason| {
            let mut found: Vec<_> = self.seen.iter().flatten().filter(|(_, s)| s.news() == Some(reason)).collect();
            found.sort_by(|a, b| a.1.steady.total_cmp(&b.1.steady).then(a.0.cmp(b.0)));
            let worked = found.first()?.1.worked;
            let sessions = found.into_iter().map(|(id, s)| (*id, s.session.project.clone())).collect();
            Some(News { reason, sessions, worked })
        })
    }

    /// Call this when the user got this news, or with `false` when it got lost on the way.
    pub fn set_told(&mut self, news: &News, told: bool) {
        for (id, _) in &news.sessions {
            if let Some(seen) = self.seen.as_mut().and_then(|seen| seen.get_mut(id)) {
                seen.told = told;
            }
        }
    }

    /// The part of this news, which the user got, that is still so. They may have answered in the meantime.
    pub fn left_of(&self, news: &News) -> Option<News> {
        let status = match news.reason {
            Reason::Done => Status::Idle,
            Reason::Waiting => Status::Waiting,
        };
        let mut left = news.clone();
        left.sessions.retain(|(id, _)| {
            // One that is not told yet has begun again since.
            self.seen.as_ref().and_then(|seen| seen.get(id)).is_some_and(|s| s.session.status == status && s.told)
        });
        (!left.sessions.is_empty()).then_some(left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Status::*;

    fn session(status: Status, project: &str) -> Session {
        Session { status, project: project.into(), process_start: None, since: None }
    }

    /// Looks every two seconds, for this long.
    fn pass(watch: &mut Watch, seconds: u32, sessions: &[(u32, Status, &str)]) {
        for _ in 0..seconds / 2 {
            watch.look(sessions.iter().map(|&(id, status, name)| (id, Some(session(status, name)))).collect(), 2.0, 0.0);
        }
    }

    fn told(watch: &mut Watch) -> Option<(String, String, String)> {
        let news = watch.news()?;
        watch.set_told(&news, true);
        Some((news.tag(), news.project().into(), news.detail()))
    }

    fn texts(tag: &str, project: &str, detail: &str) -> Option<(String, String, String)> {
        Some((tag.into(), project.into(), detail.into()))
    }

    #[test]
    fn reads_only_what_looks_like_a_status_file() {
        let read = |text: &str| Session::read(text).map(|s| (s.status, s.project));
        let real = r#"{"pid":7,"cwd":"D:\\work\\ViPet","version":"2.1.358","procStart":"134429240514112472","status":"busy","statusUpdatedAt":1798450467887}"#;
        assert_eq!(read(real), Some((Busy, "ViPet".into())));
        let session = Session::read(real).unwrap();
        assert_eq!((session.since, session.process_start), (Some(1798450467887.0), Some(134429240514112472)));
        let changed = Session::read(r#"{"status":"idle","procStart":{"a":1},"statusUpdatedAt":"soon"}"#).unwrap();
        assert_eq!((changed.since, changed.process_start), (None, None));
        assert_eq!(read(r#"{"status":"waiting","cwd":"/home/me/api/"}"#), Some((Waiting, "api".into())));
        for cwd in ["", "\\\\", "\\n", "\\u202e"] {
            assert_eq!(read(&format!(r#"{{"status":"idle","cwd":"{cwd}"}}"#)), Some((Idle, "Claude Code".into())), "{cwd}");
        }
        assert_eq!(read(r#"{"status":"idle","cwd":"C:\\a\u0007b\u202ec"}"#), Some((Idle, "abc".into())));
        let long = format!(r#"{{"status":"idle","cwd":"C:\\{}"}}"#, "é".repeat(5000));
        assert_eq!(read(&long).unwrap().1.chars().count(), LONGEST_NAME);
        for bad in ["", "{", "[]", "null", r#"{"cwd":"x"}"#, r#"{"status":"dancing"}"#, r#"{"status":3}"#, &real[..60]] {
            assert_eq!(read(bad), None, "{bad}");
        }
        assert_eq!(read(&"[".repeat(60_000)), None, "deep nesting");
    }

    #[test]
    fn tells_once_when_a_session_that_worked_is_done() {
        let mut watch = Watch::default();
        pass(&mut watch, 10, &[(1, Idle, "a")]);
        pass(&mut watch, 720, &[(1, Busy, "a")]);
        assert_eq!(watch.news(), None);
        pass(&mut watch, 2, &[(1, Idle, "a")]);
        assert_eq!(watch.news(), None, "it may go on");
        pass(&mut watch, 6, &[(1, Idle, "a")]);
        assert_eq!(told(&mut watch), texts("DONE", "a", "Claude worked 12 min"));
        pass(&mut watch, 600, &[(1, Idle, "a")]);
        assert_eq!(watch.news(), None, "only once");
        pass(&mut watch, 20, &[(1, Busy, "a")]);
        pass(&mut watch, 20, &[(1, Idle, "a")]);
        assert_eq!(watch.news(), None, "too short, and the old work does not count");
    }

    #[test]
    fn a_short_stop_is_part_of_the_work() {
        let mut watch = Watch::default();
        for _ in 0..4 {
            pass(&mut watch, 10, &[(1, Busy, "a")]);
            pass(&mut watch, 2, &[(1, Idle, "a")]);
        }
        assert_eq!(watch.news(), None);
        pass(&mut watch, 4, &[(1, Idle, "a")]);
        assert_eq!(watch.news().unwrap().reason, Reason::Done);
    }

    #[test]
    fn what_happened_before_the_first_look_is_no_news() {
        let mut watch = Watch::default();
        pass(&mut watch, 600, &[(1, Idle, "a"), (2, Waiting, "b")]);
        assert_eq!(watch.news(), None);
        // But the end of work that had already begun is. The file says when it began.
        let mut watch = Watch::default();
        let busy = Session { since: Some(1_000_000.0), ..session(Busy, "c") };
        watch.look(vec![(3, Some(busy))], 0.0, 1_000_000.0 + 3_000_000.0);
        pass(&mut watch, 6, &[(3, Idle, "c")]);
        assert_eq!(told(&mut watch), texts("DONE", "c", "Claude worked 50 min"));
    }

    #[test]
    fn tells_that_a_session_waits_until_the_user_answers() {
        let mut watch = Watch::default();
        pass(&mut watch, 4, &[(1, Busy, "a")]);
        pass(&mut watch, 8, &[(1, Waiting, "a")]);
        assert_eq!(watch.news(), None, "the user may be answering");
        pass(&mut watch, 6, &[(1, Waiting, "a")]);
        let news = watch.news().unwrap();
        assert_eq!((news.tag().as_str(), news.detail().as_str()), ("NEEDS YOU", "Claude is waiting"));
        watch.set_told(&news, true);
        assert!(watch.news().is_none() && watch.left_of(&news).as_ref() == Some(&news));
        watch.set_told(&news, false);
        assert_eq!(watch.news(), Some(news.clone()), "it got lost on the way");
        pass(&mut watch, 2, &[(1, Busy, "a")]);
        assert!(watch.news().is_none() && watch.left_of(&news).is_none(), "answered");
        pass(&mut watch, 40, &[(1, Busy, "a")]);
        pass(&mut watch, 6, &[(1, Idle, "a")]);
        assert_eq!(told(&mut watch), texts("DONE", "a", "Claude worked 42 s"), "waiting is not work");
    }

    #[test]
    fn several_share_one_note_and_the_ones_that_wait_go_first() {
        let mut watch = Watch::default();
        pass(&mut watch, 40, &[(1, Busy, "a"), (2, Busy, "b"), (3, Busy, "c"), (4, Busy, "d")]);
        pass(&mut watch, 10, &[(1, Idle, "a"), (2, Busy, "b"), (3, Busy, "c"), (4, Waiting, "d")]);
        pass(&mut watch, 10, &[(1, Idle, "a"), (2, Idle, "b"), (3, Busy, "c"), (4, Waiting, "d")]);
        assert_eq!(told(&mut watch), texts("NEEDS YOU", "d", "Claude is waiting"));
        assert_eq!(told(&mut watch), texts("2 DONE", "b", "+ a"));
        assert_eq!(told(&mut watch), None);
    }

    #[test]
    fn unreadable_files_change_nothing_and_closed_sessions_are_forgotten() {
        let mut watch = Watch::default();
        pass(&mut watch, 40, &[(1, Busy, "a"), (2, Busy, "b")]);
        watch.look(vec![(1, None), (2, None)], 2.0, 0.0);
        pass(&mut watch, 6, &[(1, Idle, "a")]);
        assert_eq!(told(&mut watch), texts("DONE", "a", "Claude worked 38 s"));
        pass(&mut watch, 40, &[(1, Busy, "a")]);
        pass(&mut watch, 6, &[(1, Idle, "a")]);
        assert!(watch.news().is_some());
        watch.look(Vec::new(), 2.0, 0.0);
        assert_eq!(watch.news(), None, "the user closed it");
    }

    #[test]
    fn a_sleeping_computer_does_not_count_as_work() {
        let mut watch = Watch::default();
        for dt in [2.0, 2.0, 30_000.0] {
            watch.look(vec![(1, Some(session(Busy, "a")))], dt, 0.0);
        }
        pass(&mut watch, 6, &[(1, Idle, "a")]);
        assert_eq!(watch.news(), None);
    }

    /// A session whose file says when its status began, in seconds.
    fn since(status: Status, seconds: f64) -> Option<Session> {
        Some(Session { since: Some(seconds * 1000.0), ..session(status, "a") })
    }

    /// Looks every two seconds after `from`, up to `to`.
    fn pass_since(watch: &mut Watch, (from, to): (u32, u32), sessions: &[(u32, Status, f64)]) {
        for now in (from + 2..=to).step_by(2) {
            let sessions = sessions.iter().map(|&(id, status, at)| (id, since(status, at))).collect();
            watch.look(sessions, 2.0, now as f64 * 1000.0);
        }
    }

    #[test]
    fn a_new_question_right_after_an_answer_is_news() {
        let mut watch = Watch::default();
        pass_since(&mut watch, (0, 10), &[(1, Busy, 0.0)]);
        pass_since(&mut watch, (10, 30), &[(1, Waiting, 11.0)]);
        let news = watch.news().unwrap();
        watch.set_told(&news, true);
        // Answered at 30.1, and no look saw it working.
        pass_since(&mut watch, (30, 38), &[(1, Waiting, 30.5)]);
        assert_eq!((watch.left_of(&news), watch.news()), (None, None), "the old question is gone");
        pass_since(&mut watch, (38, 42), &[(1, Waiting, 30.5)]);
        assert_eq!(watch.news().unwrap().reason, Reason::Waiting);
    }

    #[test]
    fn work_is_timed_by_the_file_and_not_by_the_looks() {
        for (end, is_news) in [(41.1, true), (39.5, false)] {
            let mut watch = Watch::default();
            pass_since(&mut watch, (0, 10), &[(1, Idle, 0.0)]);
            pass_since(&mut watch, (10, 40), &[(1, Busy, 10.1)]);
            pass_since(&mut watch, (40, 48), &[(1, Idle, end)]);
            assert_eq!(watch.news().is_some(), is_news, "{end}");
        }
    }

    #[test]
    fn the_newest_goes_first_within_one_look() {
        let mut watch = Watch::default();
        pass_since(&mut watch, (0, 40), &[(1, Busy, 0.0), (2, Busy, 0.0), (3, Busy, 0.0)]);
        pass_since(&mut watch, (40, 48), &[(1, Idle, 40.2), (2, Idle, 41.8), (3, Idle, 41.0)]);
        let order: Vec<_> = watch.news().unwrap().sessions.iter().map(|(id, _)| *id).collect();
        assert_eq!(order, [2, 3, 1]);
    }

    #[test]
    fn an_answered_session_leaves_the_news() {
        let mut watch = Watch::default();
        pass(&mut watch, 4, &[(1, Busy, "a"), (2, Busy, "b")]);
        pass(&mut watch, 14, &[(1, Waiting, "a"), (2, Waiting, "b")]);
        let news = watch.news().unwrap();
        watch.set_told(&news, true);
        pass(&mut watch, 2, &[(1, Busy, "a"), (2, Waiting, "b")]);
        let left = watch.left_of(&news).unwrap();
        assert_eq!((left.tag().as_str(), left.project(), left.detail().as_str()), ("NEEDS YOU", "b", "Claude is waiting"));
    }

    #[test]
    fn durations_are_short() {
        let texts = [31.0, 59.9, 60.0, 719.0, 3900.0, 7500.0].map(duration);
        assert_eq!(texts, ["31 s", "59 s", "1 min", "12 min", "65 min", "2 h 5 min"]);
    }
}

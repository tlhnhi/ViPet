package io.github.tlhnhi.vipet;

import android.content.Context;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioTrack;
import android.util.Log;

/** Plays one sound at a time, at the media volume. */
final class Speaker {
    private final Context context;
    private final AudioManager manager;
    private final Choices choices;
    private AudioTrack playing;
    /** Of the sound in `playing`. */
    private int frames;
    private String last = "none yet";

    Speaker(Context context, Choices choices) {
        this.context = context;
        this.choices = choices;
        manager = (AudioManager) context.getSystemService(Context.AUDIO_SERVICE);
    }

    /** Why the bird is silent now, or null when it can be heard. */
    String whySilent() {
        if (choices.isMuted()) {
            return "it is muted";
        }
        if (choices.volume() == 0) {
            return "its volume is 0%";
        }
        int ringer = manager.getRingerMode();
        if (ringer != AudioManager.RINGER_MODE_NORMAL) {
            return ringer == AudioManager.RINGER_MODE_VIBRATE ? "your phone is on vibrate" : "your phone is on silent";
        }
        if (manager.getMode() != AudioManager.MODE_NORMAL) {
            return "your phone is in a call";
        }
        if (manager.getStreamVolume(AudioManager.STREAM_MUSIC) == 0) {
            return "the media volume of your phone is 0";
        }
        return null;
    }

    /** For the test report. */
    String describe() {
        String silent = whySilent();
        return "bird " + choices.volume() + "%, media " + manager.getStreamVolume(AudioManager.STREAM_MUSIC) + " of "
                + manager.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
                + (silent == null ? "" : ", silent because " + silent)
                + "\nLast sound: " + (playing == null ? last : progress());
    }

    private String progress() {
        return "played " + playing.getPlaybackHeadPosition() + " of " + frames + " frames";
    }

    /** Plays 16-bit samples, instead of anything that is still playing. */
    void play(byte[] samples, int rate, int channels) {
        stop();
        String silent = whySilent();
        if (silent != null) {
            note("skipped, " + silent);
            return;
        }
        if (samples == null || samples.length == 0) {
            return;
        }
        AudioTrack track = null;
        try {
            track = new AudioTrack(
                    new AudioAttributes.Builder()
                            .setUsage(AudioAttributes.USAGE_GAME)
                            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                            .build(),
                    new AudioFormat.Builder()
                            .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                            .setSampleRate(rate)
                            .setChannelMask(channels == 2
                                    ? AudioFormat.CHANNEL_OUT_STEREO : AudioFormat.CHANNEL_OUT_MONO)
                            .build(),
                    samples.length, AudioTrack.MODE_STATIC, AudioManager.AUDIO_SESSION_ID_GENERATE);
            int written = track.write(samples, 0, samples.length);
            if (written != samples.length) {
                throw new IllegalStateException("only " + written + " of " + samples.length + " bytes were taken");
            }
            track.play();
            playing = track;
            frames = samples.length / 2 / channels;
        } catch (IllegalArgumentException | IllegalStateException | UnsupportedOperationException e) {
            // No free audio output. The bird moves its beak in silence.
            note("failed: " + e.getMessage());
            Report.log(context, "no sound: " + e.getMessage());
            if (track != null) {
                track.release();
            }
        }
    }

    void stop() {
        if (playing != null) {
            note(progress());
            playing.release();
            playing = null;
        }
    }

    /** tools/android-smoke.sh reads this too. */
    private void note(String result) {
        last = result;
        Log.i("ViPet", "Sound: " + result);
    }
}

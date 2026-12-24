package io.github.tlhnhi.vipet;

import android.content.Context;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioTrack;

/** Plays one sound at a time, at the media volume. */
final class Speaker {
    private final AudioManager manager;
    private AudioTrack playing;

    Speaker(Context context) {
        manager = (AudioManager) context.getSystemService(Context.AUDIO_SERVICE);
    }

    /** Whether a bird may sing now: not on silent or vibrate, and not during a call. */
    boolean isWelcome() {
        return manager.getRingerMode() == AudioManager.RINGER_MODE_NORMAL
                && manager.getMode() == AudioManager.MODE_NORMAL;
    }

    /** Plays 16-bit samples, instead of anything that is still playing. */
    void play(byte[] samples, int rate, int channels) {
        stop();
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
            track.write(samples, 0, samples.length);
            track.play();
            playing = track;
        } catch (IllegalArgumentException | IllegalStateException e) {
            // No free audio output. The bird moves its beak in silence.
            if (track != null) {
                track.release();
            }
        }
    }

    void stop() {
        if (playing != null) {
            playing.release();
            playing = null;
        }
    }
}

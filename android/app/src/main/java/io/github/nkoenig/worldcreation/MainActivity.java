package io.github.nkoenig.worldcreation;

import android.content.Context;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.os.Bundle;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

import com.google.androidgamesdk.GameActivity;

import java.io.File;
import java.io.IOException;
import java.nio.file.Files;

public class MainActivity extends GameActivity {
    static {
        System.loadLibrary("world_creation");
    }

    private AudioManager audio;
    private AudioFocusRequest focus;

    /** Tells the game whether it may be heard. See audio/output.rs. */
    private static native void soundAllowed(boolean allowed);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        super.onCreate(savedInstanceState);
        // The volume buttons change the game, even in a quiet moment.
        setVolumeControlStream(AudioManager.STREAM_MUSIC);
        audio = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
        AudioAttributes game = new AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_GAME)
                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                .build();
        // Android lowers our volume by itself for short messages. A call takes the sound away.
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                .setAudioAttributes(game)
                .setOnAudioFocusChangeListener(change -> {
                    if (change != AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK) {
                        soundAllowed(change == AudioManager.AUDIOFOCUS_GAIN);
                    }
                })
                .build();
    }

    @Override
    protected void onResume() {
        super.onResume();
        // Someone who turned the sound off may be listening to their own music, so leave it alone.
        soundAllowed(soundIsOff() || audio.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED);
    }

    @Override
    protected void onPause() {
        soundAllowed(false);
        audio.abandonAudioFocusRequest(focus);
        super.onPause();
    }

    /** The game writes this file when the player changes the sound in the menu. */
    private boolean soundIsOff() {
        File choice = new File(getFilesDir(), "sound.txt");
        try {
            return choice.exists() && new String(Files.readAllBytes(choice.toPath())).trim().equals("off");
        } catch (IOException problem) {
            return false;
        }
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        WindowInsetsController controller = getWindow().getInsetsController();
        if (hasFocus && controller != null) {
            controller.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            controller.hide(WindowInsets.Type.systemBars());
        }
    }
}

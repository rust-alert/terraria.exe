//! TR-9C：设备音频专项（显式 opt-in，不进默认回归）。
//!
//! 默认回归只用 [`AudioBus::silent`]；只有显式设置 `TR_ALLOW_DEVICE_AUDIO=1` 才尝试打开
//! 系统默认输出设备。无设备属于环境阻塞（panic 判阻塞），不得静默通过。

use spark_audio::{AudioBus, PcmAudio, Tone};

#[test]
#[ignore = "specialized:device-audio"]
fn device_audio_opens_default_output_and_plays_pcm() {
    if std::env::var("TR_ALLOW_DEVICE_AUDIO").as_deref() != Ok("1") {
        panic!("environment blocked: specialized device-audio requires explicit TR_ALLOW_DEVICE_AUDIO=1 opt-in");
    }
    let bus = AudioBus::try_open();
    if bus.is_muted() {
        panic!("environment blocked: no default audio output device available (AudioBus::try_open degraded to silent)");
    }
    let pcm = PcmAudio { samples: vec![0.0_f32; 4800], channels: 2, sample_rate: 48_000 };
    bus.play_pcm(&pcm).expect("device audio play_pcm failed");
    bus.play_tone(Tone::new(440.0, 50, 0.05));
    std::thread::sleep(std::time::Duration::from_millis(150));
    println!("DEVICE_AUDIO_RESULT played_ok=true");
}

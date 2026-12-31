//! TR-9C：设备音频专项（显式 opt-in，不进默认回归）。
//!
//! 默认回归只用 [`AudioBus::silent`]；只有显式设置 `TR_ALLOW_DEVICE_AUDIO=1` 才尝试打开
//! 系统默认输出设备。无设备属于环境阻塞（panic 判阻塞），不得静默通过。

use spark_audio::{AudioBus, PcmAudio, PcmStream, Tone};

/// TR-9G：离线 PCM 脉冲校验首样本、声道、采样率、静音样本与非循环自然结束（不注入额外尾音）。
#[test]
fn offline_pcm_pulse_checks_first_sample_channels_silence_and_end_tail() {
    let pcm = PcmAudio {
        samples: vec![0.75, -0.75, 0.25, -0.25, 0.0, 0.0],
        channels: 2,
        sample_rate: 48_000,
    };
    let mut stream = PcmStream::new(&pcm, false);
    assert_eq!(stream.channels(), 2);
    assert_eq!(stream.sample_rate(), 48_000);
    assert_eq!(stream.next(), Some(0.75), "首样本必须原样输出，不得补零或延迟");
    assert_eq!(stream.next(), Some(-0.75));
    assert_eq!(stream.next(), Some(0.25));
    assert_eq!(stream.next(), Some(-0.25));
    assert_eq!(stream.next(), Some(0.0), "显式静音样本保留");
    assert_eq!(stream.next(), Some(0.0));
    assert_eq!(stream.next(), None, "非循环流在源样本耗尽后必须自然结束，不追加设备尾音");
    assert_eq!(stream.next(), None, "结束后继续拉取仍应为空");
    let mut looped = PcmStream::new(&pcm, true);
    for _ in 0..pcm.samples.len() {
        assert!(looped.next().is_some());
    }
    assert_eq!(looped.next(), Some(0.75), "循环流末尾回到首样本");
    let invalid = PcmAudio { samples: vec![0.1], channels: 0, sample_rate: 0 };
    let guarded = PcmStream::new(&invalid, false);
    assert_eq!((guarded.channels(), guarded.sample_rate()), (1, 1), "非法声道/采样率按 1 兜底");
    println!("OFFLINE_PCM_RESULT first=0.75 channels=2 rate=48000 silence=2 end_tail_samples=0 looped_first=0.75");
}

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

use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceMemoItem {
    pub id: String,
    pub path: String,
    pub filename: String,
    pub duration_ms: u64,
    pub created_at_ms: u64,
}

// ---------------------------------------------------------------------------
// Real microphone capture through winmm (waveIn).
//
// The previous implementation never opened a device: it wrote a WAV of pure
// silence sized from the elapsed time. Everything below captures actual PCM.
// ---------------------------------------------------------------------------

type HWAVEIN = isize;
type MMRESULT = u32;

#[repr(C)]
#[derive(Copy, Clone)]
struct WAVEFORMATEX {
    w_format_tag: u16,
    n_channels: u16,
    n_samples_per_sec: u32,
    n_avg_bytes_per_sec: u32,
    n_block_align: u16,
    w_bits_per_sample: u16,
    cb_size: u16,
}

#[repr(C)]
struct WAVEHDR {
    lp_data: *mut u8,
    dw_buffer_length: u32,
    dw_bytes_recorded: u32,
    dw_user: usize,
    dw_flags: u32,
    dw_loops: u32,
    lp_next: *mut WAVEHDR,
    reserved: usize,
}

const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
const CALLBACK_NULL: u32 = 0;
const WAVE_FORMAT_PCM: u16 = 1;
const WHDR_DONE: u32 = 0x0000_0001;
const MMSYSERR_NOERROR: u32 = 0;

const SAMPLE_RATE: u32 = 16_000;
const CHANNELS: u16 = 1;
const BITS_PER_SAMPLE: u16 = 16;
const BUFFER_BYTES: usize = 6_400; // 200 ms at 16 kHz mono 16-bit
const BUFFER_COUNT: usize = 10;

#[link(name = "winmm")]
extern "system" {
    fn waveInGetNumDevs() -> u32;
    fn waveInOpen(
        phwi: *mut HWAVEIN,
        u_device: u32,
        pwfx: *const WAVEFORMATEX,
        dw_callback: usize,
        dw_instance: usize,
        fdw_open: u32,
    ) -> MMRESULT;
    fn waveInPrepareHeader(hwi: HWAVEIN, pwh: *mut WAVEHDR, cbwh: u32) -> MMRESULT;
    fn waveInUnprepareHeader(hwi: HWAVEIN, pwh: *mut WAVEHDR, cbwh: u32) -> MMRESULT;
    fn waveInAddBuffer(hwi: HWAVEIN, pwh: *mut WAVEHDR, cbwh: u32) -> MMRESULT;
    fn waveInStart(hwi: HWAVEIN) -> MMRESULT;
    fn waveInStop(hwi: HWAVEIN) -> MMRESULT;
    fn waveInReset(hwi: HWAVEIN) -> MMRESULT;
    fn waveInClose(hwi: HWAVEIN) -> MMRESULT;
}

struct CaptureSession {
    stop: Arc<AtomicBool>,
    samples: Arc<Mutex<Vec<u8>>>,
    join: Option<std::thread::JoinHandle<()>>,
}

struct VoiceState {
    recording: bool,
    current_id: Option<String>,
    current_path: Option<PathBuf>,
    start_instant: Option<Instant>,
    start_timestamp: u64,
    session: Option<CaptureSession>,
}

impl Default for VoiceState {
    fn default() -> Self {
        Self {
            recording: false,
            current_id: None,
            current_path: None,
            start_instant: None,
            start_timestamp: 0,
            session: None,
        }
    }
}

static VOICE_STATE: Mutex<Option<VoiceState>> = Mutex::new(None);

fn get_voice_dir() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join("lumabar").join("voice_memos");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn create_wav_header(
    data_size: u32,
    sample_rate: u32,
    channels: u16,
    bits_per_sample: u16,
) -> [u8; 44] {
    let mut header = [0u8; 44];
    let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
    let block_align = channels * (bits_per_sample / 8);

    header[0..4].copy_from_slice(b"RIFF");
    header[4..8].copy_from_slice(&(data_size.saturating_add(36)).to_le_bytes());
    header[8..12].copy_from_slice(b"WAVE");
    header[12..16].copy_from_slice(b"fmt ");
    header[16..20].copy_from_slice(&16u32.to_le_bytes());
    header[20..22].copy_from_slice(&WAVE_FORMAT_PCM.to_le_bytes());
    header[22..24].copy_from_slice(&channels.to_le_bytes());
    header[24..28].copy_from_slice(&sample_rate.to_le_bytes());
    header[28..32].copy_from_slice(&byte_rate.to_le_bytes());
    header[32..34].copy_from_slice(&block_align.to_le_bytes());
    header[34..36].copy_from_slice(&bits_per_sample.to_le_bytes());
    header[36..40].copy_from_slice(b"data");
    header[40..44].copy_from_slice(&data_size.to_le_bytes());

    header
}

/// Opens the default capture device and records until `stop` is set.
/// All Win32 objects live in this thread; only plain buffers are shared.
fn capture_loop(
    stop: Arc<AtomicBool>,
    samples: Arc<Mutex<Vec<u8>>>,
    started: Arc<AtomicBool>,
    failure: Arc<Mutex<Option<String>>>,
) {
    unsafe {
        if waveInGetNumDevs() == 0 {
            if let Ok(mut f) = failure.lock() {
                *f = Some("no capture device present".to_string());
            }
            return;
        }

        let format = WAVEFORMATEX {
            w_format_tag: WAVE_FORMAT_PCM,
            n_channels: CHANNELS,
            n_samples_per_sec: SAMPLE_RATE,
            n_avg_bytes_per_sec: SAMPLE_RATE * CHANNELS as u32 * (BITS_PER_SAMPLE as u32 / 8),
            n_block_align: CHANNELS * (BITS_PER_SAMPLE / 8),
            w_bits_per_sample: BITS_PER_SAMPLE,
            cb_size: 0,
        };

        let mut handle: HWAVEIN = 0;
        let result = waveInOpen(&mut handle, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL);
        if result != MMSYSERR_NOERROR || handle == 0 {
            if let Ok(mut f) = failure.lock() {
                *f = Some(format!("waveInOpen failed with code {}", result));
            }
            return;
        }

        // Owned here so the pointers stay valid for the whole session.
        let mut buffers: Vec<Box<[u8]>> = (0..BUFFER_COUNT)
            .map(|_| vec![0u8; BUFFER_BYTES].into_boxed_slice())
            .collect();
        let mut headers: Vec<WAVEHDR> = (0..BUFFER_COUNT)
            .map(|i| WAVEHDR {
                lp_data: buffers[i].as_mut_ptr(),
                dw_buffer_length: BUFFER_BYTES as u32,
                dw_bytes_recorded: 0,
                dw_user: 0,
                dw_flags: 0,
                dw_loops: 0,
                lp_next: std::ptr::null_mut(),
                reserved: 0,
            })
            .collect();

        let header_size = std::mem::size_of::<WAVEHDR>() as u32;
        let mut prepared = 0usize;
        for i in 0..BUFFER_COUNT {
            if waveInPrepareHeader(handle, &mut headers[i], header_size) != MMSYSERR_NOERROR {
                break;
            }
            prepared += 1;
            if waveInAddBuffer(handle, &mut headers[i], header_size) != MMSYSERR_NOERROR {
                break;
            }
        }

        if prepared == 0 {
            waveInClose(handle);
            if let Ok(mut f) = failure.lock() {
                *f = Some("could not prepare capture buffers".to_string());
            }
            return;
        }

        if waveInStart(handle) != MMSYSERR_NOERROR {
            for header in headers.iter_mut().take(prepared) {
                waveInUnprepareHeader(handle, header, header_size);
            }
            waveInClose(handle);
            if let Ok(mut f) = failure.lock() {
                *f = Some("could not start capture".to_string());
            }
            return;
        }

        started.store(true, Ordering::SeqCst);

        let collect = |headers: &mut [WAVEHDR]| {
            for header in headers.iter_mut() {
                if header.dw_flags & WHDR_DONE != 0 {
                    let count = header.dw_bytes_recorded as usize;
                    if count > 0 && !header.lp_data.is_null() {
                        let chunk = std::slice::from_raw_parts(header.lp_data, count);
                        if let Ok(mut s) = samples.lock() {
                            s.extend_from_slice(chunk);
                        }
                    }
                    header.dw_flags = 0;
                    header.dw_bytes_recorded = 0;
                    waveInAddBuffer(handle, header, header_size);
                }
            }
        };

        while !stop.load(Ordering::SeqCst) {
            collect(&mut headers);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        waveInStop(handle);
        waveInReset(handle);
        // Drain whatever the driver finished during the stop.
        collect(&mut headers);

        for header in headers.iter_mut().take(prepared) {
            waveInUnprepareHeader(handle, header, header_size);
        }
        waveInClose(handle);
        buffers.clear();
    }
}

pub fn voice_record_start(custom_id: Option<&str>) -> serde_json::Value {
    let mut guard = match VOICE_STATE.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };

    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    let id = custom_id
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| format!("memo_{}", now_ts));

    let dir = get_voice_dir();
    let file_path = dir.join(format!("{}.wav", id));

    if let Some(existing) = guard.as_ref() {
        if existing.recording {
            return json!({
                "status": "error",
                "message": "a recording is already in progress"
            });
        }
    }

    let stop = Arc::new(AtomicBool::new(false));
    let samples = Arc::new(Mutex::new(Vec::<u8>::new()));
    let started = Arc::new(AtomicBool::new(false));
    let failure = Arc::new(Mutex::new(None::<String>));

    let (stop_c, samples_c, started_c, failure_c) = (
        stop.clone(),
        samples.clone(),
        started.clone(),
        failure.clone(),
    );

    let join = std::thread::Builder::new()
        .name("lumabar-voice-capture".to_string())
        .spawn(move || capture_loop(stop_c, samples_c, started_c, failure_c));

    let join = match join {
        Ok(handle) => handle,
        Err(err) => {
            return json!({
                "status": "error",
                "message": format!("could not start capture thread: {}", err)
            });
        }
    };

    // Give the device time to open so we can report the real outcome instead
    // of claiming a recording that is not happening.
    std::thread::sleep(std::time::Duration::from_millis(250));

    if let Ok(fail) = failure.lock() {
        if let Some(message) = fail.as_ref() {
            stop.store(true, Ordering::SeqCst);
            let _ = join.join();
            return json!({ "status": "error", "message": message.clone() });
        }
    }
    if !started.load(Ordering::SeqCst) {
        stop.store(true, Ordering::SeqCst);
        let _ = join.join();
        return json!({
            "status": "error",
            "message": "the capture device did not start"
        });
    }

    let state = guard.get_or_insert_with(VoiceState::default);
    state.recording = true;
    state.current_id = Some(id.clone());
    state.current_path = Some(file_path.clone());
    state.start_instant = Some(Instant::now());
    state.start_timestamp = now_ts;
    state.session = Some(CaptureSession {
        stop,
        samples,
        join: Some(join),
    });

    json!({
        "id": id,
        "status": "recording",
        "startedAt": now_ts,
        "path": file_path.to_string_lossy()
    })
}

pub fn voice_record_stop() -> serde_json::Value {
    let mut guard = match VOICE_STATE.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };

    let state = match guard.as_mut() {
        Some(s) if s.recording => s,
        _ => {
            return json!({
                "status": "idle",
                "message": "No active recording session"
            });
        }
    };

    state.recording = false;
    let id = state
        .current_id
        .clone()
        .unwrap_or_else(|| "memo_last".to_string());
    let path = state
        .current_path
        .clone()
        .unwrap_or_else(|| get_voice_dir().join(format!("{}.wav", id)));

    let session = state.session.take();
    let mut pcm = Vec::new();

    if let Some(mut session) = session {
        session.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = session.join.take() {
            let _ = handle.join();
        }
        if let Ok(samples) = session.samples.lock() {
            pcm = samples.clone();
        }
    }

    if pcm.is_empty() {
        let _ = fs::remove_file(&path);
        return json!({
            "id": id,
            "status": "error",
            "message": "no audio was captured"
        });
    }

    let header = create_wav_header(pcm.len() as u32, SAMPLE_RATE, CHANNELS, BITS_PER_SAMPLE);
    let mut wav_bytes = Vec::with_capacity(header.len() + pcm.len());
    wav_bytes.extend_from_slice(&header);
    wav_bytes.extend_from_slice(&pcm);

    if let Err(err) = fs::write(&path, &wav_bytes) {
        return json!({
            "id": id,
            "status": "error",
            "message": format!("could not write memo: {}", err)
        });
    }

    let bytes_per_second = (SAMPLE_RATE * CHANNELS as u32 * (BITS_PER_SAMPLE as u32 / 8)) as u64;
    let duration_ms = if bytes_per_second > 0 {
        (pcm.len() as u64 * 1000) / bytes_per_second
    } else {
        0
    };

    json!({
        "id": id,
        "status": "stopped",
        "durationMs": duration_ms,
        "path": path.to_string_lossy(),
        "sizeBytes": wav_bytes.len()
    })
}

pub fn voice_play(id_or_path: &str) -> serde_json::Value {
    let trimmed = id_or_path.trim();
    if trimmed.is_empty() {
        return json!({ "status": "error", "message": "Missing memo identifier or path" });
    }

    let target_path = if Path::new(trimmed).exists() {
        PathBuf::from(trimmed)
    } else {
        let dir = get_voice_dir();
        let direct = dir.join(trimmed);
        if direct.exists() {
            direct
        } else {
            let with_ext = dir.join(format!("{}.wav", trimmed));
            if with_ext.exists() {
                with_ext
            } else {
                return json!({
                    "status": "not_found",
                    "id": trimmed,
                    "message": "Voice memo file not found"
                });
            }
        }
    };

    let path_str = target_path.to_string_lossy().to_string();
    let played = crate::win32::play_sound_file(&path_str);

    json!({
        "id": trimmed,
        "status": if played { "playing" } else { "playback_dispatched" },
        "path": path_str
    })
}

pub fn voice_delete(id_or_path: &str) -> serde_json::Value {
    let trimmed = id_or_path.trim();
    if trimmed.is_empty() {
        return json!({ "status": "error", "message": "Missing memo identifier or path" });
    }

    crate::win32::stop_sound();

    if let Ok(mut guard) = VOICE_STATE.lock() {
        if let Some(state) = guard.as_mut() {
            if state.current_id.as_deref() == Some(trimmed) {
                state.current_id = None;
                state.current_path = None;
                state.recording = false;
            }
        }
    }

    let target_path = if Path::new(trimmed).exists() {
        PathBuf::from(trimmed)
    } else {
        let dir = get_voice_dir();
        let direct = dir.join(trimmed);
        if direct.exists() {
            direct
        } else {
            let with_ext = dir.join(format!("{}.wav", trimmed));
            if with_ext.exists() {
                with_ext
            } else {
                return json!({
                    "id": trimmed,
                    "deleted": false,
                    "message": "Memo does not exist"
                });
            }
        }
    };

    let mut deleted = fs::remove_file(&target_path).is_ok();
    if !deleted {
        std::thread::sleep(std::time::Duration::from_millis(50));
        deleted = fs::remove_file(&target_path).is_ok();
    }

    json!({
        "id": trimmed,
        "deleted": deleted
    })
}

/// Reads the real duration from the WAV header instead of assuming a format.
fn wav_duration_ms(path: &Path) -> u64 {
    let bytes = match fs::read(path) {
        Ok(b) if b.len() >= 44 && &b[0..4] == b"RIFF" => b,
        _ => return 0,
    };

    let mut byte_rate: u32 = 0;
    let mut data_size: u32 = 0;
    let mut offset = 12usize;

    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;

        if id == b"fmt " && offset + 16 <= bytes.len() {
            byte_rate = u32::from_le_bytes([
                bytes[offset + 12],
                bytes[offset + 13],
                bytes[offset + 14],
                bytes[offset + 15],
            ]);
        } else if id == b"data" {
            data_size = size as u32;
            break;
        }

        offset += 8 + size + (size & 1);
    }

    if byte_rate == 0 {
        return 0;
    }
    (data_size as u64 * 1000) / byte_rate as u64
}

pub fn voice_list() -> serde_json::Value {
    let dir = get_voice_dir();
    let mut list = Vec::new();

    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("wav") {
                let filename = path
                    .file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or("")
                    .to_string();
                let id = path
                    .file_stem()
                    .and_then(|f| f.to_str())
                    .unwrap_or("")
                    .to_string();
                let meta = entry.metadata().ok();
                let created_ms = meta
                    .and_then(|m| m.created().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);

                list.push(VoiceMemoItem {
                    id,
                    path: path.to_string_lossy().to_string(),
                    filename,
                    duration_ms: wav_duration_ms(&path),
                    created_at_ms: created_ms,
                });
            }
        }
    }

    list.sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
    serde_json::to_value(list).unwrap_or(json!([]))
}

/// The capture state is global, so tests using it must not run concurrently.
#[cfg(test)]
pub static VOICE_TEST_MUTEX: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_voice_records_real_audio_or_reports_error() {
        let _guard = VOICE_TEST_MUTEX.lock().unwrap();
        let test_id = "unit_test_memo_real_capture";
        let start = voice_record_start(Some(test_id));
        let status = start["status"].as_str().unwrap().to_string();

        if status == "recording" {
            std::thread::sleep(std::time::Duration::from_millis(400));
            let stop = voice_record_stop();
            assert_eq!(stop["status"], "stopped");
            let path = stop["path"].as_str().unwrap().to_string();
            let size = fs::metadata(&path).unwrap().len();
            // Header + actual captured PCM: never a header-only silence file.
            assert!(size > 44, "recording produced no PCM data");

            let play = voice_play(test_id);
            assert!(play["status"] == "playing" || play["status"] == "playback_dispatched");

            let list = voice_list();
            assert!(list.as_array().unwrap().iter().any(|m| m["id"] == test_id));
            assert!(list
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m["duration_ms"].as_u64().unwrap() > 0));

            let del = voice_delete(test_id);
            assert_eq!(del["deleted"], true);
            assert!(!Path::new(&path).exists());
        } else {
            // No microphone: must fail loudly, and must not leave a fake memo.
            assert_eq!(status, "error");
            assert!(
                start["message"].as_str().unwrap().contains("capture")
                    || start["message"].as_str().unwrap().contains("device")
            );
            let dir = get_voice_dir();
            assert!(!dir.join(format!("{}.wav", test_id)).exists());
        }
    }

    #[test]
    fn test_voice_stop_without_session_is_idle() {
        let _guard = VOICE_TEST_MUTEX.lock().unwrap();
        let stop_idle = voice_record_stop();
        assert_eq!(stop_idle["status"], "idle");
    }

    #[test]
    fn test_voice_edge_cases() {
        let _guard = VOICE_TEST_MUTEX.lock().unwrap();
        let play_empty = voice_play("");
        assert_eq!(play_empty["status"], "error");

        let del_non_existent = voice_delete("non_existent_id_xyz");
        assert_eq!(del_non_existent["deleted"], false);
    }

    #[test]
    fn test_wav_header_is_consistent() {
        let pcm = vec![0u8; 3200];
        let header = create_wav_header(pcm.len() as u32, SAMPLE_RATE, CHANNELS, BITS_PER_SAMPLE);
        assert_eq!(&header[0..4], b"RIFF");
        assert_eq!(&header[8..12], b"WAVE");
        assert_eq!(&header[36..40], b"data");
        assert_eq!(&header[40..44], &(pcm.len() as u32).to_le_bytes());
    }
}

use anyhow::{anyhow, Result};
use libloading::{Library, Symbol};
use serde::Deserialize;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_float, c_int, c_short, c_void};
use std::path::Path;
use std::sync::Arc;

type SetLogLevelFn = unsafe extern "C" fn(log_level: c_int);
type ModelNewFn = unsafe extern "C" fn(model_path: *const c_char) -> *mut c_void;
type ModelFreeFn = unsafe extern "C" fn(model: *mut c_void);
type RecognizerNewFn = unsafe extern "C" fn(model: *mut c_void, sample_rate: c_float) -> *mut c_void;
type RecognizerFreeFn = unsafe extern "C" fn(rec: *mut c_void);
type RecognizerSetWordsFn = unsafe extern "C" fn(rec: *mut c_void, words: c_int);
type AcceptWaveformSFn =
    unsafe extern "C" fn(rec: *mut c_void, data: *const c_short, length: c_int) -> c_int;
type ResultFn = unsafe extern "C" fn(rec: *mut c_void) -> *const c_char;
type PartialResultFn = unsafe extern "C" fn(rec: *mut c_void) -> *const c_char;
type FinalResultFn = unsafe extern "C" fn(rec: *mut c_void) -> *const c_char;

#[derive(Deserialize)]
struct VoskResult {
    #[serde(default)]
    text: String,
}

#[derive(Deserialize)]
struct VoskPartial {
    #[serde(default)]
    partial: String,
}

pub enum SttOutput {
    Partial(String),
    Final(String),
    None,
}

pub struct VoskRuntime {
    lib: Arc<Library>,
}

impl VoskRuntime {
    pub fn load(lib_path: &Path) -> Result<Self> {
        let lib = unsafe { Library::new(lib_path) }
            .map_err(|e| anyhow!("Impossibile caricare libvosk.so: {}", e))?;
        unsafe {
            if let Ok(set_log) = lib.get::<SetLogLevelFn>(b"vosk_set_log_level\0") {
                set_log(-1); // quiet logs
            }
        }
        Ok(Self { lib: Arc::new(lib) })
    }

    /// Load a Vosk model once so it can be kept preloaded in memory across dictation sessions.
    pub fn load_cached_model(&self, model_path: &Path) -> Result<Arc<CachedVoskModel>> {
        let c_path = CString::new(model_path.to_string_lossy().as_bytes())?;
        let model = unsafe {
            let new_model: Symbol<ModelNewFn> = self.lib.get(b"vosk_model_new\0")?;
            new_model(c_path.as_ptr())
        };
        if model.is_null() {
            anyhow::bail!("Impossibile caricare il modello Vosk da {:?}", model_path);
        }
        Ok(Arc::new(CachedVoskModel {
            lib: self.lib.clone(),
            model,
        }))
    }
}

pub struct CachedVoskModel {
    lib: Arc<Library>,
    model: *mut c_void,
}

unsafe impl Send for CachedVoskModel {}
unsafe impl Sync for CachedVoskModel {}

impl CachedVoskModel {
    pub fn new_recognizer(&self, sample_rate: f32) -> Result<VoskRecognizer> {
        let rec = unsafe {
            let new_rec: Symbol<RecognizerNewFn> = self.lib.get(b"vosk_recognizer_new\0")?;
            new_rec(self.model, sample_rate)
        };
        if rec.is_null() {
            anyhow::bail!("Impossibile creare il riconoscitore Vosk");
        }
        unsafe {
            if let Ok(set_words) = self.lib.get::<RecognizerSetWordsFn>(b"vosk_recognizer_set_words\0") {
                set_words(rec, 0);
            }
        }
        Ok(VoskRecognizer {
            lib: self.lib.clone(),
            _model: None,
            rec,
        })
    }
}

impl Drop for CachedVoskModel {
    fn drop(&mut self) {
        unsafe {
            if !self.model.is_null() {
                if let Ok(free_model) = self.lib.get::<ModelFreeFn>(b"vosk_model_free\0") {
                    free_model(self.model);
                }
            }
        }
    }
}

pub struct VoskRecognizer {
    lib: Arc<Library>,
    _model: Option<Arc<CachedVoskModel>>,
    rec: *mut c_void,
}

unsafe impl Send for VoskRecognizer {}

impl VoskRecognizer {
    pub fn with_model(model: Arc<CachedVoskModel>, sample_rate: f32) -> Result<Self> {
        let mut r = model.new_recognizer(sample_rate)?;
        r._model = Some(model);
        Ok(r)
    }
    pub fn accept_pcm16(&mut self, samples: &[i16]) -> Result<SttOutput> {
        if samples.is_empty() {
            return Ok(SttOutput::None);
        }
        let is_final = unsafe {
            let accept: Symbol<AcceptWaveformSFn> =
                self.lib.get(b"vosk_recognizer_accept_waveform_s\0")?;
            accept(self.rec, samples.as_ptr(), samples.len() as c_int)
        };

        if is_final != 0 {
            let json = unsafe {
                let res: Symbol<ResultFn> = self.lib.get(b"vosk_recognizer_result\0")?;
                let ptr = res(self.rec);
                if ptr.is_null() {
                    return Ok(SttOutput::None);
                }
                CStr::from_ptr(ptr).to_string_lossy().to_string()
            };
            let parsed: VoskResult = serde_json::from_str(&json).unwrap_or(VoskResult {
                text: String::new(),
            });
            let text = parsed.text.trim().to_string();
            if text.is_empty() {
                Ok(SttOutput::None)
            } else {
                Ok(SttOutput::Final(text))
            }
        } else {
            let json = unsafe {
                let partial: Symbol<PartialResultFn> =
                    self.lib.get(b"vosk_recognizer_partial_result\0")?;
                let ptr = partial(self.rec);
                if ptr.is_null() {
                    return Ok(SttOutput::None);
                }
                CStr::from_ptr(ptr).to_string_lossy().to_string()
            };
            let parsed: VoskPartial = serde_json::from_str(&json).unwrap_or(VoskPartial {
                partial: String::new(),
            });
            let text = parsed.partial.trim().to_string();
            if text.is_empty() {
                Ok(SttOutput::None)
            } else {
                Ok(SttOutput::Partial(text))
            }
        }
    }

    pub fn finalize(&mut self) -> Result<Option<String>> {
        let json = unsafe {
            let fin: Symbol<FinalResultFn> = self.lib.get(b"vosk_recognizer_final_result\0")?;
            let ptr = fin(self.rec);
            if ptr.is_null() {
                return Ok(None);
            }
            CStr::from_ptr(ptr).to_string_lossy().to_string()
        };
        let parsed: VoskResult = serde_json::from_str(&json).unwrap_or(VoskResult {
            text: String::new(),
        });
        let text = parsed.text.trim().to_string();
        Ok((!text.is_empty()).then_some(text))
    }
}

impl Drop for VoskRecognizer {
    fn drop(&mut self) {
        unsafe {
            if !self.rec.is_null() {
                if let Ok(free_rec) = self.lib.get::<RecognizerFreeFn>(b"vosk_recognizer_free\0") {
                    free_rec(self.rec);
                }
            }
        }
    }
}

//! A minimal CLAP 1.2 host: scan a library, open one plugin, process stereo audio and save or
//! load its state.
//!
//! The host assumes one stereo input and one stereo output, a 44.1 kHz sample rate and blocks of
//! at most 512 frames. Other port layouts are a recorded gap.

use std::ffi::{c_char, c_void, CString};
use std::path::Path;
use std::ptr::{null, null_mut};

use ableton_clap_abi::*;
use libloading::{Library, Symbol};

/// What a plugin library says about one plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub version: String,
    pub description: String,
}

/// An error from the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostError {
    Load(String),
    MissingEntry,
    InitFailed,
    NoFactory,
    PluginNotFound(String),
    ActivateFailed,
    ProcessFailed,
    StateUnsupported,
    StateFailed,
    BadBuffer,
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Load(err) => write!(f, "cannot load the plugin: {err}"),
            Self::MissingEntry => write!(f, "the file has no clap_entry"),
            Self::InitFailed => write!(f, "the plugin init failed"),
            Self::NoFactory => write!(f, "the plugin has no plugin factory"),
            Self::PluginNotFound(id) => write!(f, "plugin {id} not found"),
            Self::ActivateFailed => write!(f, "the plugin could not start processing"),
            Self::ProcessFailed => write!(f, "the plugin reported a process error"),
            Self::StateUnsupported => write!(f, "the plugin has no clap.state extension"),
            Self::StateFailed => write!(f, "the plugin could not save or load its state"),
            Self::BadBuffer => write!(f, "left and right buffers must have the same length"),
        }
    }
}

impl std::error::Error for HostError {}

impl From<libloading::Error> for HostError {
    fn from(err: libloading::Error) -> Self {
        Self::Load(err.to_string())
    }
}

struct Entry {
    _lib: Library,
    entry: *const ClapPluginEntry,
    initialized: bool,
}

impl Entry {
    unsafe fn load(path: &Path) -> Result<Self, HostError> {
        let lib =
            Library::new(path).map_err(|e| HostError::Load(format!("{}: {e}", path.display())))?;
        let symbol: Symbol<*const ClapPluginEntry> = lib
            .get(b"clap_entry\0")
            .map_err(|_| HostError::MissingEntry)?;
        let entry = *symbol;
        if entry.is_null() {
            return Err(HostError::MissingEntry);
        }
        if (*entry).clap_version.major < 1 {
            return Err(HostError::Load("CLAP version is older than 1".to_string()));
        }
        let init = (*entry).init.ok_or(HostError::MissingEntry)?;
        let path = CString::new(path.to_string_lossy().as_bytes())
            .map_err(|_| HostError::Load("the path holds a NUL byte".to_string()))?;
        if !init(path.as_ptr()) {
            return Err(HostError::InitFailed);
        }
        Ok(Self {
            _lib: lib,
            entry,
            initialized: true,
        })
    }

    unsafe fn factory(&self) -> Result<*const ClapPluginFactory, HostError> {
        let get_factory = (*self.entry).get_factory.ok_or(HostError::NoFactory)?;
        let factory = get_factory(CLAP_PLUGIN_FACTORY_ID.as_ptr() as *const c_char);
        if factory.is_null() {
            Err(HostError::NoFactory)
        } else {
            Ok(factory as *const ClapPluginFactory)
        }
    }
}

impl Drop for Entry {
    fn drop(&mut self) {
        unsafe {
            if self.initialized {
                if let Some(deinit) = (*self.entry).deinit {
                    deinit();
                }
            }
        }
    }
}

/// One open plugin instance.
pub struct HostedPlugin {
    _entry: Entry,
    _host: Box<ClapHost>,
    plugin: *const ClapPlugin,
    info: PluginInfo,
    active: bool,
    processing: bool,
    steady_time: i64,
}

impl HostedPlugin {
    /// List the plugins in a library.
    pub fn scan(path: &Path) -> Result<Vec<PluginInfo>, HostError> {
        unsafe {
            let entry = Entry::load(path)?;
            let factory = entry.factory()?;
            let count = (*factory).get_plugin_count.ok_or(HostError::NoFactory)?(factory);
            let descriptor = (*factory)
                .get_plugin_descriptor
                .ok_or(HostError::NoFactory)?;
            let mut out = Vec::new();
            for index in 0..count {
                let desc = descriptor(factory, index);
                if !desc.is_null() {
                    out.push(info_from(desc));
                }
            }
            Ok(out)
        }
    }

    /// Open one plugin by id and start processing.
    pub fn open(path: &Path, plugin_id: &str) -> Result<Self, HostError> {
        unsafe {
            let entry = Entry::load(path)?;
            let factory = entry.factory()?;
            let host = Box::new(ClapHost {
                clap_version: CLAP_VERSION,
                host_data: null_mut(),
                name: HOST_NAME.as_ptr() as *const c_char,
                vendor: HOST_VENDOR.as_ptr() as *const c_char,
                url: HOST_URL.as_ptr() as *const c_char,
                version: HOST_VERSION.as_ptr() as *const c_char,
                get_extension: Some(host_get_extension),
                request_restart: Some(host_noop),
                request_process: Some(host_noop),
                request_callback: Some(host_noop),
            });
            let create = (*factory).create_plugin.ok_or(HostError::NoFactory)?;
            let id = CString::new(plugin_id)
                .map_err(|_| HostError::PluginNotFound(plugin_id.to_string()))?;
            let plugin = create(factory, &*host, id.as_ptr());
            if plugin.is_null() {
                return Err(HostError::PluginNotFound(plugin_id.to_string()));
            }
            let init = (*plugin).init.ok_or(HostError::InitFailed)?;
            if !init(plugin) {
                if let Some(destroy) = (*plugin).destroy {
                    destroy(plugin);
                }
                return Err(HostError::InitFailed);
            }
            let info = info_from((*plugin).desc);
            let mut hosted = Self {
                _entry: entry,
                _host: host,
                plugin,
                info,
                active: false,
                processing: false,
                steady_time: 0,
            };
            hosted.start()?;
            Ok(hosted)
        }
    }

    pub fn info(&self) -> &PluginInfo {
        &self.info
    }

    unsafe fn start(&mut self) -> Result<(), HostError> {
        let activate = (*self.plugin).activate.ok_or(HostError::ActivateFailed)?;
        if !activate(self.plugin, 44100.0, 1, 512) {
            return Err(HostError::ActivateFailed);
        }
        self.active = true;
        let start = (*self.plugin)
            .start_processing
            .ok_or(HostError::ActivateFailed)?;
        if !start(self.plugin) {
            return Err(HostError::ActivateFailed);
        }
        self.processing = true;
        Ok(())
    }

    /// Process one stereo block. The two slices must have the same length.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) -> Result<(), HostError> {
        if left.len() != right.len() {
            return Err(HostError::BadBuffer);
        }
        let process = unsafe { (*self.plugin).process.ok_or(HostError::ProcessFailed)? };
        let total = left.len();
        let mut offset = 0;
        while offset < total {
            let frames = (total - offset).min(512);
            let mut out_left = vec![0.0f32; frames];
            let mut out_right = vec![0.0f32; frames];
            let mut in_ptrs = [left[offset..].as_mut_ptr(), right[offset..].as_mut_ptr()];
            let mut out_ptrs = [out_left.as_mut_ptr(), out_right.as_mut_ptr()];
            let input = ClapAudioBuffer {
                data32: in_ptrs.as_mut_ptr(),
                data64: null_mut(),
                channel_count: 2,
                latency: 0,
                constant_mask: 0,
            };
            let mut output = ClapAudioBuffer {
                data32: out_ptrs.as_mut_ptr(),
                data64: null_mut(),
                channel_count: 2,
                latency: 0,
                constant_mask: 0,
            };
            let in_events = ClapInputEvents {
                ctx: null_mut(),
                size: Some(no_events),
                get: Some(no_event),
            };
            let out_events = ClapOutputEvents {
                ctx: null_mut(),
                try_push: Some(accept_event),
            };
            let block = ClapProcess {
                steady_time: self.steady_time,
                frames_count: frames as u32,
                transport: null(),
                audio_inputs: &input,
                audio_outputs: &mut output,
                audio_inputs_count: 1,
                audio_outputs_count: 1,
                in_events: &in_events,
                out_events: &out_events,
            };
            let status = unsafe { process(self.plugin, &block) };
            if status == CLAP_PROCESS_ERROR {
                return Err(HostError::ProcessFailed);
            }
            left[offset..offset + frames].copy_from_slice(&out_left);
            right[offset..offset + frames].copy_from_slice(&out_right);
            self.steady_time += frames as i64;
            offset += frames;
        }
        Ok(())
    }

    /// Save the plugin state through the `clap.state` extension.
    pub fn save_state(&self) -> Result<Vec<u8>, HostError> {
        unsafe {
            let state = self.state_extension()?;
            let save = (*state).save.ok_or(HostError::StateUnsupported)?;
            let mut bytes = Vec::new();
            let stream = ClapOStream {
                ctx: &mut bytes as *mut Vec<u8> as *mut c_void,
                write: Some(write_stream),
            };
            if !save(self.plugin, &stream) {
                return Err(HostError::StateFailed);
            }
            Ok(bytes)
        }
    }

    /// Load the plugin state through the `clap.state` extension.
    pub fn load_state(&mut self, bytes: &[u8]) -> Result<(), HostError> {
        unsafe {
            let state = self.state_extension()?;
            let load = (*state).load.ok_or(HostError::StateUnsupported)?;
            let mut cursor = std::io::Cursor::new(bytes);
            let stream = ClapIStream {
                ctx: &mut cursor as *mut std::io::Cursor<&[u8]> as *mut c_void,
                read: Some(read_stream),
            };
            if load(self.plugin, &stream) {
                Ok(())
            } else {
                Err(HostError::StateFailed)
            }
        }
    }

    unsafe fn state_extension(&self) -> Result<*const ClapPluginState, HostError> {
        let get = (*self.plugin)
            .get_extension
            .ok_or(HostError::StateUnsupported)?;
        let extension = get(self.plugin, CLAP_EXT_STATE.as_ptr() as *const c_char);
        if extension.is_null() {
            Err(HostError::StateUnsupported)
        } else {
            Ok(extension as *const ClapPluginState)
        }
    }
}

impl Drop for HostedPlugin {
    fn drop(&mut self) {
        unsafe {
            if self.processing {
                if let Some(stop) = (*self.plugin).stop_processing {
                    stop(self.plugin);
                }
            }
            if self.active {
                if let Some(deactivate) = (*self.plugin).deactivate {
                    deactivate(self.plugin);
                }
            }
            if let Some(destroy) = (*self.plugin).destroy {
                destroy(self.plugin);
            }
        }
    }
}

static HOST_NAME: &[u8] = b"Able-ton\0";
static HOST_VENDOR: &[u8] = b"Able-ton\0";
static HOST_URL: &[u8] = b"https://github.com/musicdev02/Able-ton\0";
static HOST_VERSION: &[u8] = b"0.1.0\0";

unsafe extern "C" fn host_get_extension(_: *const ClapHost, _: *const c_char) -> *const c_void {
    null()
}

unsafe extern "C" fn host_noop(_: *const ClapHost) {}

unsafe extern "C" fn no_events(_: *const ClapInputEvents) -> u32 {
    0
}

unsafe extern "C" fn no_event(_: *const ClapInputEvents, _: u32) -> *const ClapEventHeader {
    null()
}

unsafe extern "C" fn accept_event(_: *const ClapOutputEvents, _: *const ClapEventHeader) -> bool {
    true
}

unsafe extern "C" fn write_stream(
    stream: *const ClapOStream,
    buffer: *const c_void,
    size: u64,
) -> i64 {
    let bytes = &mut *((*stream).ctx as *mut Vec<u8>);
    let slice = std::slice::from_raw_parts(buffer as *const u8, size as usize);
    bytes.extend_from_slice(slice);
    size as i64
}

unsafe extern "C" fn read_stream(
    stream: *const ClapIStream,
    buffer: *mut c_void,
    size: u64,
) -> i64 {
    let cursor = &mut *((*stream).ctx as *mut std::io::Cursor<&[u8]>);
    let slice = std::slice::from_raw_parts_mut(buffer as *mut u8, size as usize);
    std::io::Read::read(cursor, slice)
        .map(|read| read as i64)
        .unwrap_or(-1)
}

unsafe fn text(ptr: *const c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned()
    }
}

unsafe fn info_from(desc: *const ClapPluginDescriptor) -> PluginInfo {
    PluginInfo {
        id: text((*desc).id),
        name: text((*desc).name),
        vendor: text((*desc).vendor),
        version: text((*desc).version),
        description: text((*desc).description),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_a_load_error() {
        let result = HostedPlugin::scan(Path::new("/nonexistent/plugin.clap"));
        assert!(matches!(result, Err(HostError::Load(_))));
    }

    #[test]
    fn a_plain_file_is_not_a_plugin() {
        let path = std::env::temp_dir().join("ableton-clap-not-a-plugin.clap");
        std::fs::write(&path, b"not a library").unwrap();
        let result = HostedPlugin::scan(&path);
        let _ = std::fs::remove_file(&path);
        assert!(matches!(result, Err(HostError::Load(_))));
    }

    #[test]
    fn errors_have_a_readable_message() {
        assert_eq!(
            HostError::PluginNotFound("x".into()).to_string(),
            "plugin x not found"
        );
    }
}

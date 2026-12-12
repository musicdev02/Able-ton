//! A tiny MIT-licensed CLAP plugin used to check the host.
//!
//! It has two plugins: a gain of 0.5 and a plugin that aborts on purpose. The gain plugin also
//! implements `clap.state`, so the host can save and restore its state.

use std::ffi::{c_char, c_void, CStr};
use std::ptr::{null, null_mut};

use ableton_clap_abi::*;

const GAIN_ID: &CStr = c"dev.ableton.stub.gain";
const CRASH_ID: &CStr = c"dev.ableton.stub.crash";

struct Features([*const c_char; 1]);
unsafe impl Sync for Features {}
static NO_FEATURES: Features = Features([null()]);

struct Descriptors([ClapPluginDescriptor; 2]);
// The descriptors hold raw pointers to static strings, so they are safe to share.
unsafe impl Sync for Descriptors {}

static DESCRIPTORS: Descriptors = Descriptors([
    ClapPluginDescriptor {
        clap_version: CLAP_VERSION,
        id: GAIN_ID.as_ptr(),
        name: c"Able-ton Stub Gain".as_ptr(),
        vendor: c"Able-ton".as_ptr(),
        url: c"https://github.com/musicdev02/Able-ton".as_ptr(),
        manual_url: c"".as_ptr(),
        support_url: c"".as_ptr(),
        version: c"0.1.0".as_ptr(),
        description: c"Halves the input. For host tests only.".as_ptr(),
        features: NO_FEATURES.0.as_ptr(),
    },
    ClapPluginDescriptor {
        clap_version: CLAP_VERSION,
        id: CRASH_ID.as_ptr(),
        name: c"Able-ton Stub Crash".as_ptr(),
        vendor: c"Able-ton".as_ptr(),
        url: c"https://github.com/musicdev02/Able-ton".as_ptr(),
        manual_url: c"".as_ptr(),
        support_url: c"".as_ptr(),
        version: c"0.1.0".as_ptr(),
        description: c"Aborts in process. For crash isolation tests only.".as_ptr(),
        features: NO_FEATURES.0.as_ptr(),
    },
]);

#[repr(C)]
struct StubPlugin {
    plugin: ClapPlugin,
    gain: f32,
    crash: bool,
}

unsafe extern "C" fn plugin_init(_: *const ClapPlugin) -> bool {
    true
}

unsafe extern "C" fn plugin_destroy(plugin: *const ClapPlugin) {
    drop(Box::from_raw(plugin as *mut StubPlugin));
}

unsafe extern "C" fn plugin_activate(
    _plugin: *const ClapPlugin,
    _sample_rate: f64,
    _min_frames: u32,
    _max_frames: u32,
) -> bool {
    true
}

unsafe extern "C" fn plugin_deactivate(_: *const ClapPlugin) {}

unsafe extern "C" fn plugin_start_processing(_: *const ClapPlugin) -> bool {
    true
}

unsafe extern "C" fn plugin_stop_processing(_: *const ClapPlugin) {}

unsafe extern "C" fn plugin_reset(_: *const ClapPlugin) {}

unsafe extern "C" fn plugin_process(plugin: *const ClapPlugin, process: *const ClapProcess) -> i32 {
    let stub = &mut *(plugin as *mut StubPlugin);
    if stub.crash {
        std::process::abort();
    }
    let process = &*process;
    let frames = process.frames_count as usize;
    if process.audio_inputs_count == 0 || process.audio_outputs_count == 0 {
        return CLAP_PROCESS_CONTINUE;
    }
    let input = &*process.audio_inputs;
    let output = &mut *process.audio_outputs;
    let channels = input.channel_count.min(output.channel_count).min(2) as usize;
    for channel in 0..channels {
        let source = *input.data32.add(channel);
        let target = *output.data32.add(channel);
        if source.is_null() || target.is_null() {
            continue;
        }
        for frame in 0..frames {
            *target.add(frame) = *source.add(frame) * stub.gain;
        }
    }
    for channel in channels..output.channel_count as usize {
        let target = *output.data32.add(channel);
        if !target.is_null() {
            std::ptr::write_bytes(target, 0, frames);
        }
    }
    CLAP_PROCESS_CONTINUE
}

static STATE: ClapPluginState = ClapPluginState {
    save: Some(state_save),
    load: Some(state_load),
};

unsafe extern "C" fn plugin_get_extension(
    _: *const ClapPlugin,
    id: *const c_char,
) -> *const c_void {
    if id.is_null() {
        return null();
    }
    if CStr::from_ptr(id) == c"clap.state" {
        &STATE as *const ClapPluginState as *const c_void
    } else {
        null()
    }
}

unsafe extern "C" fn plugin_on_main_thread(_: *const ClapPlugin) {}

unsafe extern "C" fn state_save(plugin: *const ClapPlugin, stream: *const ClapOStream) -> bool {
    let stub = &*(plugin as *const StubPlugin);
    let Some(write) = (*stream).write else {
        return false;
    };
    let bytes = stub.gain.to_le_bytes();
    write(stream, bytes.as_ptr() as *const c_void, 4) == 4
}

unsafe extern "C" fn state_load(plugin: *const ClapPlugin, stream: *const ClapIStream) -> bool {
    let stub = &mut *(plugin as *mut StubPlugin);
    let Some(read) = (*stream).read else {
        return false;
    };
    let mut bytes = [0u8; 4];
    if read(stream, bytes.as_mut_ptr() as *mut c_void, 4) != 4 {
        return false;
    }
    stub.gain = f32::from_le_bytes(bytes);
    true
}

unsafe extern "C" fn get_plugin_count(_: *const ClapPluginFactory) -> u32 {
    2
}

unsafe extern "C" fn get_plugin_descriptor(
    _: *const ClapPluginFactory,
    index: u32,
) -> *const ClapPluginDescriptor {
    DESCRIPTORS.0.get(index as usize).map_or(null(), |d| d)
}

unsafe extern "C" fn create_plugin(
    _: *const ClapPluginFactory,
    _host: *const ClapHost,
    plugin_id: *const c_char,
) -> *const ClapPlugin {
    if plugin_id.is_null() {
        return null();
    }
    let id = CStr::from_ptr(plugin_id);
    let (desc, crash) = if id == GAIN_ID {
        (&DESCRIPTORS.0[0], false)
    } else if id == CRASH_ID {
        (&DESCRIPTORS.0[1], true)
    } else {
        return null();
    };
    let stub = Box::new(StubPlugin {
        plugin: ClapPlugin {
            desc,
            plugin_data: null_mut(),
            init: Some(plugin_init),
            destroy: Some(plugin_destroy),
            activate: Some(plugin_activate),
            deactivate: Some(plugin_deactivate),
            start_processing: Some(plugin_start_processing),
            stop_processing: Some(plugin_stop_processing),
            reset: Some(plugin_reset),
            process: Some(plugin_process),
            get_extension: Some(plugin_get_extension),
            on_main_thread: Some(plugin_on_main_thread),
        },
        gain: 0.5,
        crash,
    });
    let raw = Box::into_raw(stub);
    (*raw).plugin.plugin_data = raw as *mut c_void;
    &(*raw).plugin
}

static FACTORY: ClapPluginFactory = ClapPluginFactory {
    get_plugin_count: Some(get_plugin_count),
    get_plugin_descriptor: Some(get_plugin_descriptor),
    create_plugin: Some(create_plugin),
};

unsafe extern "C" fn entry_init(_: *const c_char) -> bool {
    true
}

unsafe extern "C" fn entry_deinit() {}

unsafe extern "C" fn entry_get_factory(factory_id: *const c_char) -> *const c_void {
    if factory_id.is_null() {
        return null();
    }
    if CStr::from_ptr(factory_id) == c"clap.plugin-factory" {
        &FACTORY as *const ClapPluginFactory as *const c_void
    } else {
        null()
    }
}

/// The one exported symbol of a CLAP library.
#[no_mangle]
pub static clap_entry: ClapPluginEntry = ClapPluginEntry {
    clap_version: CLAP_VERSION,
    init: Some(entry_init),
    deinit: Some(entry_deinit),
    get_factory: Some(entry_get_factory),
};

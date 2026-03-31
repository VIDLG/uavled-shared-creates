use std::sync::{Mutex, OnceLock};

fn current_device_slot() -> &'static Mutex<Option<String>> {
    static CURRENT_DEVICE: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    CURRENT_DEVICE.get_or_init(|| Mutex::new(None))
}

pub fn get_current_device() -> Option<String> {
    current_device_slot().lock().unwrap().clone()
}

pub fn set_current_device(device: Option<String>) {
    let mut guard = current_device_slot().lock().unwrap();
    *guard = device;
}

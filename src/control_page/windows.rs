use super::{RadioState, Reading, Screen};
use windows::{
    core::{w, BSTR, PCWSTR, VARIANT},
    Devices::{
        Bluetooth::BluetoothAdapter,
        Radios::{Radio, RadioAccessStatus, RadioKind, RadioState as WinState},
    },
    Foundation::IAsyncOperation,
    Win32::{
        Devices::Display::{
            DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
            GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
        },
        Foundation::POINT,
        Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONULL},
        System::{
            Com::{
                CoCreateInstance, CoSetProxyBlanket, CLSCTX_INPROC_SERVER, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
            },
            Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE},
            WinRT::{
                RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED, RO_INIT_SINGLETHREADED, RO_INIT_TYPE,
            },
            Wmi::{
                IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY,
                WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_GENERIC_FLAG_TYPE,
            },
        },
    },
};

/// Balance successful initializations, including S_FALSE. An existing apartment with a
/// different model can still be used by this thread.
struct Apartment(bool);
impl Apartment {
    fn new(mode: RO_INIT_TYPE) -> Self {
        Self(unsafe { RoInitialize(mode) }.is_ok())
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { RoUninitialize() }
        }
    }
}

pub(super) type Permission = windows::core::Result<IAsyncOperation<RadioAccessStatus>>;
pub(super) fn permission() -> Permission {
    // Windows requires the permission request to originate on the UI thread.
    thread_local! {static UI_APARTMENT:Apartment=Apartment::new(RO_INIT_SINGLETHREADED);}
    UI_APARTMENT.with(|_| Radio::RequestAccessAsync())
}

fn enumerate() -> (Vec<Radio>, bool) {
    let mut out = Vec::new();
    let all = Radio::GetRadiosAsync().and_then(|op| op.get());
    let complete = all.is_ok();
    if let Ok(list) = all {
        for radio in list {
            out.push(radio);
        }
    }
    if !out.iter().any(|r| r.Kind().ok() == Some(RadioKind::Bluetooth)) {
        if let Ok(radio) = BluetoothAdapter::GetDefaultAsync()
            .and_then(|op| op.get())
            .and_then(|adapter| adapter.GetRadioAsync())
            .and_then(|op| op.get())
        {
            out.push(radio);
        }
    }
    (out, complete)
}
fn kind(index: usize) -> RadioKind {
    if index == 0 {
        RadioKind::WiFi
    } else {
        RadioKind::Bluetooth
    }
}

fn summarize(states: &[WinState], complete: bool) -> RadioState {
    if states.is_empty() {
        return if complete {
            RadioState::Missing
        } else {
            RadioState::Unknown
        };
    }
    let on = states.contains(&WinState::On);
    let off = states.contains(&WinState::Off);
    match (on, off) {
        (true, true) => RadioState::Mixed,
        (true, false) => RadioState::On,
        (false, true) => RadioState::Off,
        _ if states.iter().all(|s| *s == WinState::Disabled) => RadioState::Locked,
        _ => RadioState::Unknown,
    }
}
pub(super) fn radios() -> [RadioState; 2] {
    let _apartment = Apartment::new(RO_INIT_MULTITHREADED);
    let (devices, complete) = enumerate();
    [0, 1].map(|index| {
        let states: Vec<_> = devices
            .iter()
            .filter(|r| r.Kind().ok() == Some(kind(index)))
            .map(|r| r.State().unwrap_or(WinState::Unknown))
            .collect();
        summarize(&states, complete)
    })
}
pub(super) fn set_radio(permission: Permission, index: usize, on: bool) -> Result<(), &'static str> {
    let _apartment = Apartment::new(RO_INIT_MULTITHREADED);
    let access = permission
        .and_then(|op| op.get())
        .map_err(|_| "无法请求无线电权限，请打开系统设置")?;
    if access != RadioAccessStatus::Allowed {
        return Err("Windows 未允许切换，请打开对应系统设置");
    }
    let wanted = if on { WinState::On } else { WinState::Off };
    let (devices, _) = enumerate();
    let mut found = false;
    let mut denied = false;
    for device in devices.iter().filter(|r| r.Kind().ok() == Some(kind(index))) {
        let state = device.State().unwrap_or(WinState::Unknown);
        if state == WinState::Disabled || state == WinState::Unknown {
            continue;
        }
        found = true;
        if wanted != state
            && device.SetStateAsync(wanted).and_then(|op| op.get()).ok() != Some(RadioAccessStatus::Allowed)
        {
            denied = true;
        }
    }
    if !found {
        Err("设备已移除或受硬件开关控制")
    } else if denied {
        Err("设备拒绝切换，请在 Windows 设置中检查")
    } else {
        Ok(())
    }
}

fn to_percent(min: u32, current: u32, max: u32) -> Option<u8> {
    if max <= min {
        return None;
    }
    let range = u64::from(max - min);
    Some(((u64::from(current.clamp(min, max) - min) * 100 + range / 2) / range) as u8)
}
fn from_percent(min: u32, percent: u8, max: u32) -> u32 {
    min + ((u64::from(max - min) * u64::from(percent.min(100)) + 50) / 100) as u32
}
struct Physical(Vec<PHYSICAL_MONITOR>);
impl Drop for Physical {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyPhysicalMonitors(&self.0);
        }
    }
}
impl Physical {
    fn selected(screen: &Screen) -> Option<Self> {
        unsafe {
            let monitor = MonitorFromPoint(
                POINT {
                    x: screen.center.0,
                    y: screen.center.1,
                },
                MONITOR_DEFAULTTONULL,
            );
            if monitor.is_invalid() {
                return None;
            }
            let mut count = 0;
            GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count).ok()?;
            // A cloned/spanned target may represent several physical monitors. Do not alter an arbitrary one.
            if count != 1 {
                return None;
            }
            let mut monitors = vec![PHYSICAL_MONITOR::default()];
            GetPhysicalMonitorsFromHMONITOR(monitor, &mut monitors).ok()?;
            Some(Self(monitors))
        }
    }
    fn read(&self) -> Option<(u32, u32, u32)> {
        let (mut min, mut value, mut max) = (0, 0, 0);
        let ok = unsafe { GetMonitorBrightness(self.0[0].hPhysicalMonitor, &mut min, &mut value, &mut max) };
        (ok != 0 && max > min).then_some((min, value, max))
    }
    fn brightness(&self, set: Option<u8>) -> Option<Reading<Option<u8>>> {
        let (min, v, max) = self.read()?;
        let Some(percent) = set else {
            return Some(Reading::new(to_percent(min, v, max)));
        };
        let ok =
            unsafe { SetMonitorBrightness(self.0[0].hPhysicalMonitor, from_percent(min, percent, max)) } != 0;
        let current = self.read().and_then(|(min, v, max)| to_percent(min, v, max));
        Some(Reading {
            value: current,
            error: (!ok).then_some("显示器拒绝调整亮度，请检查 DDC/CI 设置"),
        })
    }
}
fn wbem() -> Option<IWbemServices> {
    unsafe {
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
        let empty = BSTR::new();
        let services = locator
            .ConnectServer(&BSTR::from(r"ROOT\WMI"), &empty, &empty, &empty, 0, &empty, None)
            .ok()?;
        CoSetProxyBlanket(
            &services,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            PCWSTR::null(),
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )
        .ok()?;
        Some(services)
    }
}
fn query(services: &IWbemServices, wql: &str) -> Vec<IWbemClassObject> {
    let mut objects = Vec::new();
    unsafe {
        let flags = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
        let Ok(rows) = services.ExecQuery(&BSTR::from("WQL"), &BSTR::from(wql), flags, None) else {
            return objects;
        };
        loop {
            let mut row = [None];
            let mut count = 0;
            let status = rows.Next(1500, &mut row, &mut count);
            if status.is_err() || count == 0 {
                break;
            }
            if let Some(o) = row[0].take() {
                objects.push(o);
            }
            if objects.len() >= 64 {
                break;
            }
        }
    }
    objects
}
fn field(obj: &IWbemClassObject, name: PCWSTR) -> Option<VARIANT> {
    let mut value = VARIANT::default();
    unsafe { obj.Get(name, 0, &mut value, None, None) }.ok()?;
    Some(value)
}
fn string_field(obj: &IWbemClassObject, name: PCWSTR) -> Option<String> {
    BSTR::try_from(&field(obj, name)?).ok().map(|s| s.to_string())
}
fn pnp_instance(id: &str) -> Option<String> {
    let value = id.strip_prefix(r"\\?\")?.split("#{").next()?.replace('#', r"\");
    value
        .to_ascii_uppercase()
        .starts_with(r"DISPLAY\")
        .then(|| value.to_ascii_lowercase())
}
fn same_instance(instance: &str, id: &str) -> bool {
    // WMI appends a numeric target suffix, e.g. DISPLAY\BOE...\..._0.
    let canonical = instance
        .rsplit_once('_')
        .filter(|(_, s)| !s.is_empty() && s.bytes().all(|ch| ch.is_ascii_digit()))
        .map_or(instance, |(i, _)| i);
    instance.eq_ignore_ascii_case(id) || canonical.eq_ignore_ascii_case(id)
}
fn internal(services: &IWbemServices, screen: &Screen) -> Option<(String, u8)> {
    let rows = query(
        services,
        "SELECT InstanceName, CurrentBrightness FROM WmiMonitorBrightness WHERE Active=TRUE",
    );
    let id = pnp_instance(&screen.id);
    let single = rows.len() == 1 && screen.single;
    rows.iter().find_map(|o| {
        let instance = string_field(o, w!("InstanceName"))?;
        if id.as_deref().map_or(!single, |id| !same_instance(&instance, id)) {
            return None;
        }
        let value = u32::try_from(&field(o, w!("CurrentBrightness"))?).ok()?;
        Some((instance, value.min(100) as u8))
    })
}
fn wmi_set(s: &IWbemServices, instance: &str, value: u8) -> Option<()> {
    let target = query(s, "SELECT * FROM WmiMonitorBrightnessMethods WHERE Active=TRUE")
        .into_iter()
        .find(|row| string_field(row, w!("InstanceName")).is_some_and(|v| v.eq_ignore_ascii_case(instance)))?;
    let path = BSTR::from(string_field(&target, w!("__RELPATH"))?.as_str());
    let mut class = None;
    unsafe {
        s.GetObject(
            &BSTR::from("WmiMonitorBrightnessMethods"),
            WBEM_GENERIC_FLAG_TYPE(0),
            None,
            Some(&mut class),
            None,
        )
        .ok()?;
        let mut signature = None;
        class?
            .GetMethod(w!("WmiSetBrightness"), 0, &mut signature, std::ptr::null_mut())
            .ok()?;
        let args = signature?.SpawnInstance(0).ok()?;
        args.Put(w!("Brightness"), 0, &VARIANT::from(value), 0).ok()?;
        args.Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0).ok()?;
        let mut output = None;
        s.ExecMethod(
            &path,
            &BSTR::from("WmiSetBrightness"),
            WBEM_GENERIC_FLAG_TYPE(0),
            None,
            &args,
            Some(&mut output),
            None,
        )
        .ok()?;
        if let Some(result) = output
            .and_then(|o| field(&o, w!("ReturnValue")))
            .and_then(|v| u32::try_from(&v).ok())
        {
            if result != 0 {
                return None;
            }
        }
    }
    Some(())
}
pub(super) fn brightness(screen: &Screen, set: Option<u8>) -> Reading<Option<u8>> {
    let _apartment = Apartment::new(RO_INIT_MULTITHREADED);
    let selected;
    let screen = if set.is_some() {
        let connected = crate::display_layout::connected();
        let Some(current) = connected.iter().find(|d| d.id == screen.id) else {
            return Reading {
                value: None,
                error: Some("所选显示器已断开"),
            };
        };
        selected = Screen::from_display(current, connected.len() == 1);
        &selected
    } else {
        screen
    };
    if let Some(result) = Physical::selected(screen).and_then(|p| p.brightness(set)) {
        return result;
    }
    let Some(services) = wbem() else {
        return Reading::new(None);
    };
    let Some((instance, value)) = internal(&services, screen) else {
        return Reading::new(None);
    };
    let Some(requested) = set else {
        return Reading::new(Some(value));
    };
    let ok = wmi_set(&services, &instance, requested).is_some();
    Reading {
        value: internal(&services, screen).map(|(_, v)| v),
        error: (!ok).then_some("Windows 未允许调整此显示器的亮度"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn v3_controls_brightness_and_radio_ranges() {
        assert_eq!(to_percent(10, 35, 110), Some(25));
        assert_eq!(to_percent(45, 45, 45), None);
        assert_eq!(from_percent(10, 25, 110), 35);
        assert_eq!(from_percent(0, 100, u32::MAX), u32::MAX);
        let id = pnp_instance(r"\\?\DISPLAY#BOE0ABC#4&16a&0&UID678#{123456}").unwrap();
        assert!(same_instance(r"DISPLAY\BOE0ABC\4&16a&0&UID678_0", &id));
        assert!(!same_instance(r"DISPLAY\BOE0ABC\4&16a&0&UID679_0", &id));
        assert_eq!(summarize(&[], false), RadioState::Unknown);
        assert_eq!(summarize(&[], true), RadioState::Missing);
        assert_eq!(summarize(&[WinState::Disabled], true), RadioState::Locked);
        assert_eq!(
            summarize(&[WinState::On, WinState::Off], true).target(),
            Some(true)
        );
    }
}

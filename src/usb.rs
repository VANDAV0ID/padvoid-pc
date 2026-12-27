//! What the USB port of a controller is like, and whether that can cause trouble.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Speed {
    Low,
    Full,
    High,
    Super,
    SuperPlus,
}

impl Speed {
    pub fn label(self) -> &'static str {
        match self {
            Speed::Low => "Low speed, 1.5 Mbit/s",
            Speed::Full => "Full speed, 12 Mbit/s",
            Speed::High => "High speed, 480 Mbit/s",
            Speed::Super => "SuperSpeed, 5 Gbit/s",
            Speed::SuperPlus => "SuperSpeed+, 10 Gbit/s or more",
        }
    }
}

/// How a device is asked for new data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Endpoint {
    pub address: u8,
    /// Lowest two bits of the descriptor: 3 is an interrupt endpoint.
    pub kind: u8,
    pub interval: u8,
}

/// Longest time between two questions to an interrupt endpoint, in microseconds.
fn interval_us(speed: Speed, interval: u8) -> u32 {
    match speed {
        // Whole milliseconds. Windows rounds down to a power of two.
        Speed::Low | Speed::Full => {
            let ms = u32::from(interval.max(1)).min(32);
            (1 << ms.ilog2()) * 1000
        }
        // A power of two in steps of 125 microseconds.
        _ => 125 << (u32::from(interval.clamp(1, 16)) - 1),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hub {
    pub name: String,
    /// The hub gets its power from the PC and shares it among all devices.
    pub bus_powered: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UsbPort {
    /// Tells this port from every other one, also on a hub of the same kind.
    pub location: Option<String>,
    /// Number of the port on the hub that the controller is plugged into.
    pub port: Option<u32>,
    /// Hubs between the controller and the PC's own ports, nearest first.
    pub hubs: Vec<Hub>,
    /// The part of the PC that serves the port, such as "Intel USB 3.20 eXtensible Host Controller".
    pub host: Option<String>,
    pub speed: Option<Speed>,
    /// What the port itself can do.
    pub port_usb3: Option<bool>,
    pub type_c: Option<bool>,
    /// Current that the controller asks for.
    pub max_ma: Option<u32>,
    /// Endpoints that deliver input.
    pub inputs: Vec<Endpoint>,
    /// Other devices on the same hub.
    pub neighbours: Vec<String>,
    /// Windows reports trouble with this port.
    pub problem: Option<String>,
}

impl UsbPort {
    /// Reports per second that the connection allows.
    pub fn highest_rate(&self) -> Option<u32> {
        let speed = self.speed?;
        self.inputs.iter().filter(|e| e.kind == 3).map(|e| 1_000_000 / interval_us(speed, e.interval)).max()
    }

    pub fn place(&self) -> String {
        let port = self.port.map_or("Unknown port".to_owned(), |p| format!("Port {p}"));
        match self.hubs.first() {
            Some(h) => format!("{port} of {}", h.name),
            None => format!("{port} on the PC"),
        }
    }
}

/// Reads a port from Linux's `/sys`. `device` is any folder below the USB device's own one.
pub fn from_sysfs(device: &std::path::Path) -> Option<UsbPort> {
    let read = |p: &std::path::Path, name: &str| std::fs::read_to_string(p.join(name)).ok().map(|s| s.trim().to_owned());
    let is_device = |p: &std::path::Path| p.join("busnum").exists() && p.join("devpath").exists();
    let own = device.ancestors().find(|p| is_device(p))?;
    // The path "2.4.1" means port 1 of a hub on port 4 of a hub on port 2.
    let path = read(own, "devpath")?;
    let mut hubs = Vec::new();
    let mut host = None;
    for p in own.ancestors().skip(1).filter(|p| is_device(p)) {
        let name = read(p, "product").unwrap_or_else(|| "USB hub".into());
        if read(p, "devpath").as_deref() == Some("0") {
            host = Some(name);
            break;
        }
        // Bit 6 of the attributes says that a device has its own power supply.
        let attributes = read(p, "bmAttributes").and_then(|a| u8::from_str_radix(&a, 16).ok());
        hubs.push(Hub { name, bus_powered: attributes.is_some_and(|a| a & 0x40 == 0) });
    }
    let speed = match read(own, "speed")?.as_str() {
        "1.5" => Speed::Low,
        "12" => Speed::Full,
        "480" => Speed::High,
        "5000" => Speed::Super,
        _ => Speed::SuperPlus,
    };
    let mut inputs = Vec::new();
    for interface in std::fs::read_dir(own).into_iter().flatten().flatten() {
        for e in std::fs::read_dir(interface.path()).into_iter().flatten().flatten() {
            let hex = |name: &str| read(&e.path(), name).and_then(|v| u8::from_str_radix(&v, 16).ok());
            if let (Some(address), Some(kind), Some(interval)) = (hex("bEndpointAddress"), hex("bmAttributes"), hex("bInterval"))
                && address & 0x80 != 0
            {
                inputs.push(Endpoint { address, kind: kind & 3, interval });
            }
        }
    }
    Some(UsbPort {
        location: Some(own.to_string_lossy().into_owned()),
        port: path.rsplit('.').next().and_then(|p| p.parse().ok()),
        hubs,
        host,
        speed: Some(speed),
        max_ma: read(own, "bMaxPower").and_then(|p| p.trim_end_matches("mA").parse().ok()),
        inputs,
        ..Default::default()
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Good,
    Note,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Advice {
    pub level: Level,
    pub title: String,
    pub text: String,
}

/// Judges a port. `drops` counts how often the controller vanished in the last ten minutes.
pub fn advice(p: &UsbPort, drops: usize) -> Vec<Advice> {
    let mut v = Vec::new();
    let mut add = |level, title: &str, text: String| v.push(Advice { level, title: title.into(), text });
    if let Some(e) = &p.problem {
        add(Level::Warning, "The port reports a problem", format!("{e} Try another port and another cable."));
    }
    if drops >= 2 {
        add(
            Level::Warning,
            "The connection was lost several times",
            format!(
                "The device vanished {drops} times in the last 10 minutes. If you did not unplug it, the cable or the \
                 port is loose."
            ),
        );
    }
    if p.speed == Some(Speed::Low) {
        add(
            Level::Warning,
            "Low speed connection",
            "At 1.5 Mbit/s, a device cannot send more than 125 reports per second. This is how the device was built. No \
             other port changes it."
                .into(),
        );
    }
    let powered_by_pc = p.hubs.iter().any(|h| h.bus_powered);
    match p.hubs.len() {
        0 => {}
        n => {
            let what = if n == 1 { "a USB hub".to_owned() } else { format!("{n} USB hubs in a row") };
            let level = if n > 1 || powered_by_pc { Level::Warning } else { Level::Note };
            let title = if n > 1 { "Connected through several hubs" } else { "Connected through a hub" };
            let mut text = format!(
                "The device goes through {what}. All devices on it share one connection to the PC, which can add jitter. \
                 Ports on monitors, keyboards and the front of some cases are hubs too."
            );
            if powered_by_pc {
                text.push_str(" A hub without its own power supply can also drop out when its devices draw much current.");
            }
            text.push_str(" For the steadiest input, use a port directly on the PC.");
            add(level, title, text);
        }
    }
    if let Some(hz) = p.highest_rate().filter(|h| *h <= 125) {
        let ms = 1000 / hz.max(1);
        let text = format!("The device asks to be read {hz} times per second at most, which is up to {ms} ms between reports.");
        add(Level::Note, "Slow polling by design", text);
    }
    if let Some(ma) = p.max_ma.filter(|m| *m > 500 && p.port_usb3 == Some(false)) {
        add(Level::Warning, "The port may not give enough power", format!("The device asks for {ma} mA. A USB 2 port gives 500 mA."));
    }
    if p.neighbours.len() >= 4 {
        add(
            Level::Note,
            "Many devices share this hub",
            format!("{} other devices are connected next to it. Cameras, drives and audio devices use the most time.", p.neighbours.len()),
        );
    }
    v.sort_by_key(|a| std::cmp::Reverse(a.level));
    if v.is_empty() {
        v.push(Advice {
            level: Level::Good,
            title: "This port is a good choice".into(),
            text: "The device is connected directly to the PC, and the port reports no problem.".into(),
        });
    }
    v
}

/// Endpoints and requested current from a configuration descriptor. `super_speed` changes the unit
/// of the current.
pub fn parse_configuration(d: &[u8], super_speed: bool) -> (Vec<Endpoint>, Option<u32>) {
    let mut inputs = Vec::new();
    let mut ma = None;
    let mut rest = d;
    while let [len, kind, ..] = *rest {
        let len = usize::from(len);
        if len < 2 || len > rest.len() {
            break;
        }
        let part = &rest[..len];
        match kind {
            2 if len >= 9 => ma = Some(u32::from(part[8]) * if super_speed { 8 } else { 2 }),
            5 if len >= 7 && part[2] & 0x80 != 0 => {
                inputs.push(Endpoint { address: part[2], kind: part[3] & 3, interval: part[6] });
            }
            _ => {}
        }
        rest = &rest[len..];
    }
    (inputs, ma)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn direct() -> UsbPort {
        UsbPort {
            port: Some(3),
            speed: Some(Speed::Full),
            port_usb3: Some(true),
            inputs: vec![Endpoint { address: 0x81, kind: 3, interval: 1 }],
            max_ma: Some(500),
            ..Default::default()
        }
    }

    #[test]
    fn a_direct_port_gets_no_warning() {
        let a = advice(&direct(), 0);
        assert_eq!((a.len(), a[0].level), (1, Level::Good));
        assert_eq!(direct().place(), "Port 3 on the PC");
        assert_eq!(advice(&direct(), 1)[0].level, Level::Good, "unplugging once is normal");
    }

    #[test]
    fn hubs_and_problems_are_pointed_out() {
        let hub = |bus_powered| Hub { name: "Generic hub".into(), bus_powered };
        let one = UsbPort { hubs: vec![hub(false)], ..direct() };
        assert_eq!(advice(&one, 0)[0].level, Level::Note);
        assert_eq!(one.place(), "Port 3 of Generic hub");
        let weak = UsbPort { hubs: vec![hub(true)], ..direct() };
        assert_eq!(advice(&weak, 0)[0].level, Level::Warning);
        let two = UsbPort { hubs: vec![hub(false), hub(false)], ..direct() };
        assert!(advice(&two, 0)[0].text.contains("2 USB hubs"));
        let broken = UsbPort { problem: Some("Not enough power.".into()), hubs: vec![hub(false)], ..direct() };
        let a = advice(&broken, 3);
        assert_eq!(a.iter().filter(|x| x.level == Level::Warning).count(), 2);
        assert_eq!(a.last().unwrap().level, Level::Note, "the most important comes first");
    }

    #[test]
    fn endpoint_intervals_give_the_highest_rate() {
        for (speed, interval, hz) in [
            (Speed::Full, 1, 1000),
            (Speed::Full, 4, 250),
            (Speed::Full, 5, 250),
            (Speed::Full, 10, 125),
            (Speed::Low, 8, 125),
            (Speed::High, 1, 8000),
            (Speed::High, 4, 1000),
            (Speed::Super, 1, 8000),
        ] {
            let p = UsbPort { speed: Some(speed), inputs: vec![Endpoint { address: 0x81, kind: 3, interval }], ..Default::default() };
            assert_eq!(p.highest_rate(), Some(hz), "{speed:?} {interval}");
        }
        assert_eq!(UsbPort::default().highest_rate(), None);
        // A slow controller is worth a note, not a warning.
        let slow = UsbPort { inputs: vec![Endpoint { address: 0x81, kind: 3, interval: 8 }], ..direct() };
        assert_eq!(advice(&slow, 0)[0].level, Level::Note);
    }

    #[test]
    fn linux_folders_are_read() {
        let root = std::env::temp_dir().join(format!("padvoid-sysfs-{}", std::process::id()));
        let put = |folder: &str, files: &[(&str, &str)]| {
            let d = root.join(folder);
            std::fs::create_dir_all(&d).unwrap();
            files.iter().for_each(|(n, v)| std::fs::write(d.join(n), format!("{v}\n")).unwrap());
        };
        put("usb1", &[("busnum", "1"), ("devpath", "0"), ("product", "xHCI Host Controller"), ("speed", "480")]);
        put("usb1/1-2", &[("busnum", "1"), ("devpath", "2"), ("product", "USB2.0 Hub"), ("speed", "480"), ("bmAttributes", "e0")]);
        put("usb1/1-2/1-2.4", &[("busnum", "1"), ("devpath", "2.4"), ("product", "Pad"), ("speed", "12"), ("bMaxPower", "250mA")]);
        put("usb1/1-2/1-2.4/interface/ep_81", &[("bEndpointAddress", "81"), ("bmAttributes", "03"), ("bInterval", "04")]);
        put("usb1/1-2/1-2.4/interface/ep_02", &[("bEndpointAddress", "02"), ("bmAttributes", "03"), ("bInterval", "08")]);
        let p = from_sysfs(&root.join("usb1/1-2/1-2.4/interface")).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!((p.port, p.speed, p.max_ma, p.highest_rate()), (Some(4), Some(Speed::Full), Some(250), Some(250)));
        assert_eq!(p.hubs, [Hub { name: "USB2.0 Hub".into(), bus_powered: false }]);
        assert_eq!(p.host.as_deref(), Some("xHCI Host Controller"));
    }

    #[test]
    fn configuration_descriptors_are_read() {
        let d = [
            9, 2, 41, 0, 1, 1, 0, 0x80, 250, // configuration, 500 mA
            9, 4, 0, 0, 2, 3, 0, 0, 0, // interface
            9, 0x21, 0x11, 1, 0, 1, 0x22, 0x40, 0, // HID
            7, 5, 0x84, 3, 64, 0, 4, // input
            7, 5, 0x03, 3, 64, 0, 4, // output
        ];
        let (inputs, ma) = parse_configuration(&d, false);
        assert_eq!(inputs, [Endpoint { address: 0x84, kind: 3, interval: 4 }]);
        assert_eq!(ma, Some(500));
        assert_eq!(parse_configuration(&d, true).1, Some(2000));
        for n in 0..d.len() {
            parse_configuration(&d[..n], false);
        }
        assert_eq!(parse_configuration(&[0, 0, 0], false).0, []);
    }
}

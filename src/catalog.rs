//! Built-in names for common controllers, so that identification works offline.

use crate::model::Family::{self, *};

pub struct Entry {
    pub vid: u16,
    pub pid: u16,
    pub family: Family,
    pub name: &'static str,
}

const fn e(vid: u16, pid: u16, family: Family, name: &'static str) -> Entry {
    Entry { vid, pid, family, name }
}

const ENTRIES: &[Entry] = &[
    e(0x045E, 0x028E, Xbox360, "Xbox 360 Controller"),
    e(0x045E, 0x028F, Xbox360, "Xbox 360 Wireless Controller"),
    e(0x045E, 0x0291, Xbox360, "Xbox 360 Wireless Receiver"),
    e(0x045E, 0x0719, Xbox360, "Xbox 360 Wireless Receiver"),
    e(0x045E, 0x02A1, Xbox360, "Xbox 360 Wireless Controller"),
    e(0x045E, 0x02D1, XboxOne, "Xbox One Controller"),
    e(0x045E, 0x02DD, XboxOne, "Xbox One Controller"),
    e(0x045E, 0x02E0, XboxOne, "Xbox One S Controller"),
    e(0x045E, 0x02EA, XboxOne, "Xbox One S Controller"),
    e(0x045E, 0x02FD, XboxOne, "Xbox One S Controller"),
    e(0x045E, 0x0B20, XboxOne, "Xbox One S Controller"),
    e(0x045E, 0x02FF, XboxOne, "Xbox One Controller"),
    e(0x045E, 0x02E3, XboxElite, "Xbox Elite Controller"),
    e(0x045E, 0x0B00, XboxElite, "Xbox Elite Controller Series 2"),
    e(0x045E, 0x0B05, XboxElite, "Xbox Elite Controller Series 2"),
    e(0x045E, 0x0B22, XboxElite, "Xbox Elite Controller Series 2"),
    e(0x045E, 0x0B0A, XboxAdaptive, "Xbox Adaptive Controller"),
    e(0x045E, 0x0B0C, XboxAdaptive, "Xbox Adaptive Controller"),
    e(0x045E, 0x0B21, XboxAdaptive, "Xbox Adaptive Controller"),
    e(0x045E, 0x0B12, XboxSeries, "Xbox Series X|S Controller"),
    e(0x045E, 0x0B13, XboxSeries, "Xbox Series X|S Controller"),
    e(0x054C, 0x0268, DualShock3, "DualShock 3"),
    e(0x054C, 0x05C4, DualShock4, "DualShock 4"),
    e(0x054C, 0x09CC, DualShock4, "DualShock 4 (2nd generation)"),
    e(0x054C, 0x0BA0, DualShock4, "DualShock 4 USB Wireless Adaptor"),
    e(0x054C, 0x0CE6, DualSense, "DualSense Wireless Controller"),
    e(0x054C, 0x0DF2, DualSenseEdge, "DualSense Edge Wireless Controller"),
    e(0x057E, 0x2006, JoyCon, "Joy-Con (L)"),
    e(0x057E, 0x2007, JoyCon, "Joy-Con (R)"),
    e(0x057E, 0x2009, SwitchPro, "Switch Pro Controller"),
    e(0x2E8A, 0x10DD, GcUltimate, "GC Ultimate"),
    e(0x2E8A, 0x10DF, Generic, "ProGCC"),
    e(0x28DE, 0x1102, SteamController, "Steam Controller"),
    e(0x28DE, 0x1142, SteamController, "Steam Controller (wireless)"),
    e(0x28DE, 0x1205, SteamDeck, "Steam Deck"),
    e(0x18D1, 0x9400, Stadia, "Stadia Controller"),
    e(0x0738, 0x4726, Xbox360, "Mad Catz Xbox 360 Controller"),
    e(0x046D, 0xC21D, XInputCompatible, "Logitech F310"),
    e(0x046D, 0xC21E, XInputCompatible, "Logitech F510"),
    e(0x046D, 0xC21F, XInputCompatible, "Logitech F710"),
    e(0x046D, 0xC216, Generic, "Logitech F310 (DirectInput mode)"),
    e(0x046D, 0xC218, Generic, "Logitech F510 (DirectInput mode)"),
    e(0x046D, 0xC219, Generic, "Logitech F710 (DirectInput mode)"),
];

const VENDORS: &[(u16, &str)] = &[
    (0x0079, "DragonRise"),
    (0x044F, "Thrustmaster"),
    (0x045E, "Microsoft"),
    (0x046D, "Logitech"),
    (0x054C, "Sony"),
    (0x057E, "Nintendo"),
    (0x0738, "Mad Catz"),
    (0x0955, "NVIDIA"),
    (0x0E6F, "PDP"),
    (0x0F0D, "HORI"),
    (0x10F5, "Turtle Beach"),
    (0x1532, "Razer"),
    (0x18D1, "Google"),
    (0x20D6, "PowerA"),
    (0x24C6, "PowerA"),
    (0x28DE, "Valve"),
    (0x2DC8, "8BitDo"),
    (0x31E3, "Wooting"),
    (0x3285, "Nacon"),
    (0x3537, "GameSir"),
    (0x37D7, "Flydigi"),
];

pub fn find(vid: u16, pid: u16) -> Option<&'static Entry> {
    static WOOTING: Entry = e(0x31E3, 0, AnalogKeyboard, "Wooting keyboard");
    ENTRIES.iter().find(|x| x.vid == vid && x.pid == pid).or((vid == 0x31E3).then_some(&WOOTING))
}

pub fn vendor(vid: u16) -> Option<&'static str> {
    VENDORS.iter().find(|v| v.0 == vid).map(|v| v.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn entries_are_unique() {
        let ids: HashSet<_> = ENTRIES.iter().map(|x| (x.vid, x.pid)).collect();
        assert_eq!(ids.len(), ENTRIES.len());
        assert!(VENDORS.is_sorted_by_key(|v| v.0));
    }
}

//! Vehicle catalogue for GTA III: The Definitive Edition (1.112).
//!
//! The order of `VEHICLES` is also the order of thumbnails in the embedded atlas
//! (`VEHICLES[i]` uses atlas cell `i`), so keep this list and the atlas generator in sync.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Category {
    Cars = 0,
    Emergency = 1,
    Vans = 2,
    Dodo = 3,
    Boats = 4,
}

pub const CATEGORY_COUNT: usize = 5;

#[derive(Clone, Copy, Debug)]
pub struct Vehicle {
    /// Model ID passed to CStreaming::RequestModel and the tank-cheat spawn routine.
    pub id: u16,
    /// Name shown in the menu and in notifications.
    pub name: &'static str,
    pub category: Category,
}

/// Start and end (exclusive) index of every category inside `VEHICLES`.
pub const CATEGORY_RANGES: [(usize, usize); CATEGORY_COUNT] = [
    (0, 26),  // Cars
    (26, 39), // Emergency & public services
    (39, 50), // Vans & trucks
    (50, 51), // Dodo
    (51, 56), // Boats
];

pub const VEHICLES: [Vehicle; 56] = [
    // ---------------------------------------------------------------- Cars (26)
    Vehicle {
        id: 101,
        name: "Infernus",
        category: Category::Cars,
    },
    Vehicle {
        id: 105,
        name: "Cheetah",
        category: Category::Cars,
    },
    Vehicle {
        id: 119,
        name: "Banshee",
        category: Category::Cars,
    },
    Vehicle {
        id: 92,
        name: "Stinger",
        category: Category::Cars,
    },
    Vehicle {
        id: 111,
        name: "Kuruma",
        category: Category::Cars,
    },
    Vehicle {
        id: 102,
        name: "Blista",
        category: Category::Cars,
    },
    Vehicle {
        id: 90,
        name: "Landstalker",
        category: Category::Cars,
    },
    Vehicle {
        id: 91,
        name: "Idaho",
        category: Category::Cars,
    },
    Vehicle {
        id: 94,
        name: "Perennial",
        category: Category::Cars,
    },
    Vehicle {
        id: 95,
        name: "Sentinel",
        category: Category::Cars,
    },
    Vehicle {
        id: 96,
        name: "Patriot",
        category: Category::Cars,
    },
    Vehicle {
        id: 99,
        name: "Stretch",
        category: Category::Cars,
    },
    Vehicle {
        id: 100,
        name: "Manana",
        category: Category::Cars,
    },
    Vehicle {
        id: 108,
        name: "Moonbeam",
        category: Category::Cars,
    },
    Vehicle {
        id: 109,
        name: "Esperanto",
        category: Category::Cars,
    },
    Vehicle {
        id: 112,
        name: "Bobcat",
        category: Category::Cars,
    },
    Vehicle {
        id: 114,
        name: "BF Injection",
        category: Category::Cars,
    },
    Vehicle {
        id: 115,
        name: "Hearse",
        category: Category::Cars,
    },
    Vehicle {
        id: 129,
        name: "Stallion",
        category: Category::Cars,
    },
    Vehicle {
        id: 134,
        name: "Mafia Sentinel",
        category: Category::Cars,
    },
    Vehicle {
        id: 135,
        name: "Yardie Lobo",
        category: Category::Cars,
    },
    Vehicle {
        id: 136,
        name: "Yakuza Stinger",
        category: Category::Cars,
    },
    Vehicle {
        id: 137,
        name: "Diablo Stallion",
        category: Category::Cars,
    },
    Vehicle {
        id: 138,
        name: "Cartel Cruiser",
        category: Category::Cars,
    },
    Vehicle {
        id: 133,
        name: "Mr Wongs",
        category: Category::Cars,
    },
    Vehicle {
        id: 132,
        name: "Bellyup",
        category: Category::Cars,
    },
    // -------------------------------------------------- Emergency & services (13)
    Vehicle {
        id: 116,
        name: "Police",
        category: Category::Emergency,
    },
    Vehicle {
        id: 107,
        name: "FBI Car",
        category: Category::Emergency,
    },
    Vehicle {
        id: 117,
        name: "Enforcer",
        category: Category::Emergency,
    },
    Vehicle {
        id: 122,
        name: "Rhino",
        category: Category::Emergency,
    },
    Vehicle {
        id: 123,
        name: "Barracks OL",
        category: Category::Emergency,
    },
    Vehicle {
        id: 97,
        name: "Firetruck",
        category: Category::Emergency,
    },
    Vehicle {
        id: 106,
        name: "Ambulance",
        category: Category::Emergency,
    },
    Vehicle {
        id: 110,
        name: "Taxi",
        category: Category::Emergency,
    },
    Vehicle {
        id: 128,
        name: "Cabbie",
        category: Category::Emergency,
    },
    Vehicle {
        id: 148,
        name: "Borgnine Taxi",
        category: Category::Emergency,
    },
    Vehicle {
        id: 121,
        name: "Bus",
        category: Category::Emergency,
    },
    Vehicle {
        id: 127,
        name: "Coach",
        category: Category::Emergency,
    },
    Vehicle {
        id: 118,
        name: "Securicar",
        category: Category::Emergency,
    },
    // ------------------------------------------------------- Vans & trucks (11)
    Vehicle {
        id: 93,
        name: "Linerunner",
        category: Category::Vans,
    },
    Vehicle {
        id: 98,
        name: "Trashmaster",
        category: Category::Vans,
    },
    Vehicle {
        id: 103,
        name: "Pony",
        category: Category::Vans,
    },
    Vehicle {
        id: 104,
        name: "Mule",
        category: Category::Vans,
    },
    Vehicle {
        id: 113,
        name: "Mr Whoopee",
        category: Category::Vans,
    },
    Vehicle {
        id: 130,
        name: "Rumpo",
        category: Category::Vans,
    },
    Vehicle {
        id: 139,
        name: "Hoods Rumpo XL",
        category: Category::Vans,
    },
    Vehicle {
        id: 145,
        name: "Flatbed",
        category: Category::Vans,
    },
    Vehicle {
        id: 146,
        name: "Yankee",
        category: Category::Vans,
    },
    Vehicle {
        id: 147,
        name: "Escape",
        category: Category::Vans,
    },
    Vehicle {
        id: 149,
        name: "Toyz Van",
        category: Category::Vans,
    },
    // ---------------------------------------------------------------- Dodo (1)
    Vehicle {
        id: 126,
        name: "Dodo",
        category: Category::Dodo,
    },
    // --------------------------------------------------------------- Boats (5)
    Vehicle {
        id: 120,
        name: "Predator",
        category: Category::Boats,
    },
    Vehicle {
        id: 142,
        name: "Speeder",
        category: Category::Boats,
    },
    Vehicle {
        id: 143,
        name: "Reefer",
        category: Category::Boats,
    },
    Vehicle {
        id: 144,
        name: "Panlantic",
        category: Category::Boats,
    },
    Vehicle {
        id: 150,
        name: "Ghost",
        category: Category::Boats,
    },
];

pub const CATEGORIES: [Category; CATEGORY_COUNT] = [
    Category::Cars,
    Category::Emergency,
    Category::Vans,
    Category::Dodo,
    Category::Boats,
];

impl Category {
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Option<Self> {
        CATEGORIES.get(index).copied()
    }

    pub fn vehicles(self) -> &'static [Vehicle] {
        let (start, end) = CATEGORY_RANGES[self.index()];
        &VEHICLES[start..end]
    }

    pub fn start_index(self) -> usize {
        CATEGORY_RANGES[self.index()].0
    }
}

/// Finds a vehicle by its game model ID. Returns its atlas/display index and the vehicle.
pub fn find_by_id(id: u16) -> Option<(usize, &'static Vehicle)> {
    VEHICLES.iter().enumerate().find(|(_, v)| v.id == id)
}

/// Returns the default "last vehicle" (Infernus, ID 101).
pub fn default_vehicle() -> &'static Vehicle {
    &VEHICLES[0]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalogue_is_consistent() {
        assert_eq!(VEHICLES.len(), 56);
        let mut ids = HashSet::new();
        for (index, v) in VEHICLES.iter().enumerate() {
            assert!(ids.insert(v.id), "duplicate vehicle id {}", v.id);
            let (start, end) = CATEGORY_RANGES[v.category.index()];
            assert!(
                index >= start && index < end,
                "{} is outside its category range",
                v.name
            );
        }
        let total: usize = CATEGORIES.iter().map(|c| c.vehicles().len()).sum();
        assert_eq!(total, VEHICLES.len());
        assert_eq!(find_by_id(122).unwrap().1.name, "Rhino");
        assert_eq!(find_by_id(101).unwrap().0, 0);
        assert!(find_by_id(999).is_none());
    }
}

//! Terrain pigments, sky gradient and sunlight. Team dyes and interactive blocks stay consistent.
use rift_arena::Arena;
pub struct Theme {
    pub basalt: u32,
    pub stone: u32,
    pub soil: u32,
    pub turf: u32,
    pub tile: u32,
    pub beam: u32,
    pub copper: u32,
    pub plank: u32,
    pub bark: u32,
    pub leaf: u32,
    pub bloom: u32,
    pub lamp: u32,
    pub sky: [u32; 4],
    pub sun: u32,
}
pub fn theme(arena: Arena) -> Theme {
    let [
        basalt,
        stone,
        soil,
        turf,
        tile,
        beam,
        copper,
        plank,
        bark,
        leaf,
        bloom,
        lamp,
        deep,
        low,
        horizon,
        zenith,
        sun,
    ] = match arena {
        Arena::Sunvault => [
            0x412537, 0xa44827, 0xc76d39, 0xeab152, 0xfff2b4, 0x763231, 0xfca527, 0xd78646, 0x6b4934,
            0x09867b, 0xdd522b, 0xfff495, 0xad3648, 0xed7031, 0xffd776, 0x3b9dd0, 0xffe6b8,
        ],
        Arena::Breakwater => [
            0x805034, 0x714126, 0x844c35, 0x6da37c, 0xffedcd, 0x282133, 0xe69d3f, 0xba7545, 0x623622,
            0x238f7d, 0xc73131, 0xffdb70, 0x176b89, 0x69bdcc, 0xffedc4, 0x5fb6e3, 0xffedcf,
        ],
        Arena::Crags => [
            0x242836, 0x706051, 0x824735, 0x98bd45, 0xf0c877, 0x542835, 0xdc793c, 0xe49f56, 0x693725,
            0x2f8651, 0xb3cd38, 0xfffa96, 0x15434a, 0x578370, 0xfbf5b5, 0x7bc9cd, 0xfff2b4,
        ],
        Arena::Fjord => [
            0x142842, 0x436480, 0x6b98b3, 0xd2f3ff, 0xf2ffff, 0x233043, 0xf99126, 0x7bafc5, 0x475976,
            0x7feefb, 0xb6e8fe, 0xffc064, 0x345579, 0x82b3c9, 0xeafaff, 0x5994c8, 0xe2f5ff,
        ],
        Arena::Caldera => [
            0x311f30, 0x813939, 0x572739, 0xc6704f, 0xffe3b3, 0x441a30, 0xc99646, 0xe9a77d, 0x4d2534,
            0x58834c, 0xe03d21, 0xffbb37, 0x371a2a, 0x8f3442, 0xffb264, 0x7b3b58, 0xffdcca,
        ],
        Arena::Spires => [
            0x1b183c, 0x383058, 0x262049, 0x325572, 0x7ec1d2, 0x291743, 0x883abe, 0x465392, 0x96d8de,
            0x1ad1cf, 0xea578a, 0xfff6b4, 0x191433, 0x373264, 0x985381, 0x29234a, 0xe2deff,
        ],
        Arena::Highlands => [
            0x3a2634, 0x705c69, 0x8e7375, 0xa2b678, 0xf7ebce, 0x92332b, 0xc83928, 0x343346, 0x492531,
            0xe987aa, 0xfdbfd1, 0xffd070, 0xd4b1ce, 0xeac2c5, 0xffe3cd, 0x85b4db, 0xffe5d6,
        ],
        Arena::Summit => [
            0x337887, 0xf2e7d2, 0xc9a87e, 0x87a847, 0xfffff3, 0x427b99, 0x2b99aa, 0xe7c586, 0x6e5536,
            0x548446, 0xde8a4c, 0xffda6e, 0x257f9e, 0x6acace, 0xfff8da, 0x55afe0, 0xfff0cd,
        ],
    };
    Theme {
        basalt,
        stone,
        soil,
        turf,
        tile,
        beam,
        copper,
        plank,
        bark,
        leaf,
        bloom,
        lamp,
        sky: [deep, low, horizon, zenith],
        sun,
    }
}

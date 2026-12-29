//! Produce a reviewable contract without linking the schema generator into any client.
use super::*;
use serde_json::json;
use std::{fs, path::Path};
use world::Terrain;

// The first frame supplies edits relative to the client's own generated terrain.
// A change to that terrain breaks old clients even if every JSON field stays identical.
fn terrain_checksum(arena: Arena, mode: Mode) -> String {
    let terrain = Terrain::on_map(mode, arena);
    let mut hash = crc32fast::Hasher::new();
    let bounds = arena.bounds();
    for y in 0..bounds.y {
        for z in -bounds.z..bounds.z {
            for x in -bounds.x..bounds.x {
                let b = terrain.get(IVec3::new(x, y, z));
                hash.update(&serde_json::to_vec(&b).unwrap());
            }
        }
    }
    format!("{:08x}", hash.finalize())
}

#[test]
fn published_protocol() {
    let mut maps = std::collections::BTreeMap::new();
    for arena in Arena::ALL {
        for mode in [Mode::Core, Mode::Flag] {
            maps.insert(format!("{}/{}", arena.path(), mode.path()), terrain_checksum(arena, mode));
        }
    }
    let spec = json!({
        "version": PROTOCOL_VERSION,
        "tickRate": HZ, "seats": SLOTS,"arenas":Arena::ALL.map(|a|(a.path(),a.slots())),
        "terrainCrc32": maps,
        "keys": {
            "forward": key::FORWARD, "back": key::BACK, "left": key::LEFT, "right": key::RIGHT,
            "jump": key::JUMP, "sprint": key::SPRINT, "sneak": key::SNEAK,
            "action": key::ACTION
        },
        "clientToRoom": schemars::schema_for!(Input),
        "roomToClient": schemars::schema_for!(wire::Packet),
        "botMotion": {"refreshTicks": wire::MOTION_TICKS, "maxPositionError": wire::MAX_ERROR},
        "snapshotEncoding": "lz4-postcard", "patchBits": wire::PATCH_FIELDS, "transportControls": ["ack", "resync"],
    });
    let content = serde_json::to_string_pretty(&spec).unwrap() + "\n";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../protocol/v{PROTOCOL_VERSION}.json"));
    if std::env::var("RIFTWARD_UPDATE_SCHEMA").as_deref() == Ok("1") {
        fs::write(&path, &content).unwrap();
    }
    assert!(
        fs::read_to_string(&path).as_ref().is_ok_and(|s| *s == content),
        "The wire format or base map changed. Increment PROTOCOL_VERSION, then run \
         RIFTWARD_UPDATE_SCHEMA=1 cargo test -p rift-arena --lib published_protocol"
    );
}

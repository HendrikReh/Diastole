# Level format

One text line is one map row, read from the bottom of the level to the top.
Levels are compiled into the game, so rebuild after editing. `cargo test`
checks that every level parses and that no lane is a dead end.

```
title: Name shown on arrival
speed: 3.2            // scroll speed, units per second
#.=.....=.#  spore sine 6 0  // eleven cells, then optional cues separated by ;
```

| Cell | Meaning |
| --- | --- |
| `.` | open |
| `#` | wall |
| `b` | wall carrying a bloom turret, which throws rings of seeds |
| `c` | wall carrying a spitter, which aims at the ship |
| `=` | smashable panel hiding nectar |
| `s` | valve that opens and closes with the heartbeat |
| `$` | stash of nectar |
| `~` | false nectar: a lure held by jaws, which snap when the ship comes close. Only where it is dark, and never as the only way through |

The folder `bionic` holds the regions of the bionic world, in the same format with the same cells. There `b` is an emitter, `c` a
gun, `=` a plug and `s` a shutter.

Cues: `guardian`, `shop`, `boss`, or a wave `<enemy> <path> <count> <x>`.

* Enemies: `spore` `moth` `dangler` `dart` `puffball` `gourd`
* The same six in the bionic world: `mite` `wiremoth` `suture` `lancet` `node` `hauler`. Three or more in a wave hang on a keeper and
  fire together. The names come from `FLIERS` in [design.rs](../../src/design.rs). The [Glasswing example](../../docs/testing.md#content-catalogue) adds a variant and previews its model.
* Paths: `sine` `vee` `loop` `sweep` `rise` (from behind) `fall` `stair` `swing` `dive`
* Below a `b` or `c` the map has to be open, or no shot reaches it. Six of them within six rows is the most, and no region
  has fewer spitters than the one before.
* Leave the seven rows before a `guardian` or `boss` open: that is where the fight takes place.
* The field is as wide as the screen. Leave more than one way through most rows, and put waves on both sides and in the middle.
* `x` runs from -20 (left) to 20 (right), and one cell is 4 wide. Members of `fall` and `dive` waves come down side by side,
  up to 10 away from it. For `loop`, `sweep` and `stair` its sign picks the direction.

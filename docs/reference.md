# Flight reference

[How to play](../README.md#play) · [How to update this page](testing.md#verification-tiers)

## Keyboard defaults

Action | Key
--- | ---
UP | W
DOWN | S
LEFT | A
RIGHT | D
FIRE | SPACE
BOMB | B
HOLD BREATH | LEFT SHIFT
SHIELD | E

## Mac settings

Section | Setting | Default
--- | --- | ---
DISPLAY | SCREEN | WINDOW
DISPLAY | GRAPHICS | AUTO
DISPLAY | SHOW FPS | OFF
SOUND | MUSIC | 8
SOUND | EFFECTS | 8
SOUND | VOICE | 8
DIFFICULTY | GAME SPEED | 100%
DIFFICULTY | GOD MODE | OFF
CONTROLS | MOUSE SENSITIVITY | 5

## Grafter prices

Each step gives the cost in nectar to reach that level. The starting gun comes with the ship. Repairs restore all health.

Graft or supply | Key | Limit | Costs by level
--- | --- | --- | ---
Thorns | thorns | 4 | included, 396, 612, 828
Fan Spines | spines | 3 | 160, 352, 544
Back Thorn | backthorn | 2 | 90, 198
Hornets | hornets | 3 | 220, 484, 748
Sunlance | lance | 3 | 240, 528, 816
Burrs | burrs | 2 | 260, 572
Burst Pod | bomb | 5 | 80, 80, 80, 80, 80
Resin Husk | husk | 3 | 150, 330, 510
Quick Sap | sap | 3 | 110, 242, 374
Deeper Breath | breath | 3 | 120, 264, 408
Regrowth | repair | 1 | 100
Spare Seed | life | 5 | 400, 400, 400, 400, 400

## Ships and gifts

Kind | Key | Name
--- | --- | ---
Ship | samara | Winged Seed
Ship | dandelion | Dandelion
Ship | burr | Burr
Ship | coconut | Coconut
Gift | bark | Thick Bark
Gift | bitter | Bitter Thorns
Gift | lungs | Kelp Lungs
Gift | blood | Cold Blood
Gift | nerves | Bare Nerves
Gift | tooth | Sweet Tooth
Gift | bones | Hollow Bones
Gift | snail | Snail's Pulse
Gift | spores | Hungry Spores

## Regions

World | Number | Title
--- | --- | ---
living | 1 | The Canopy
living | 2 | The Drowned Wood
living | 3 | The Reef
living | 4 | The Bone Desert
living | 5 | The High Ridge
living | 6 | The Midnight Trench
living | 7 | The Lava Field
bionic | 1 | The Plated Skin
bionic | 2 | The Red Mains
bionic | 3 | The Cradles
bionic | 4 | The Bone Works
bionic | 5 | The Quiet Mind
bionic | 6 | The Engine Heart

## Command line

~~~text
DIASTOLE
  --record <file>     record a headless flight to a new .flight file. Use --press 1:pause,2:pause to pause and resume
  --replay <file>     check a .flight file with this same binary, without other options
  --seed <number>     use a repeatable flight seed with --demo or --headless
  --headless          fly one automated campaign without a display, sound, assets or player files
  --demo              let the autopilot play
  --bold              the autopilot flies close past shots and without the shield, for points
  --world <name>      living or bionic, instead of the last one chosen
  --ship <name>       samara, dandelion, burr or coconut, instead of the last one chosen
  --level <1-7>       start on a level. The bionic world has 6
  --god               take no hull damage
  --mute              start silent
  --shots <dir>       save screenshots
  --every <seconds>   screenshot interval (default 5); 0 films every frame at 30 a second
  --steady <list>     take the pictures at these seconds instead, such as 4,12.5, and exit. Every run draws the same, shows no window
                      and leaves a note beside each picture
  --bare              hide the interface
  --bursts            show every kind of hit and explosion, on the title screen
  --quit-after <s>    exit after this many seconds, 0.1 or more
  --warp <x>          run the simulation x times faster, 0.1 to 8
  --kit <0-4>         start with every graft at this level
  --gifts <list>      start with these gifts, such as bark,nerves
  --nectar <n>        start with this much nectar
  --at <cue>          skip to the guardian, shop or boss
  --over <end>        skip to the screen after a flight that was lost or won
  --size <w>x<h>      window size, instead of the display setting
  --press <list>      press these at these seconds, such as 2:down,3:accept
  --touch             the mouse is a finger, as on an iPhone. Goes with --size 1748x804, the iPhone lying on its side.
                      In --press, tap@437x200 taps there, and down@, move@ and up@ move a finger that stays
  --hot <seconds>     draw as an iPhone that gets hot after this many seconds. Goes with --touch
  --graphics <name>   auto, high or fast, instead of the setting
  --uncapped          do not wait for the display, to measure speed
  --help              show this list
~~~

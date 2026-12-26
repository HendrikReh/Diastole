#!/bin/zsh
# Draws tools/icon.png and the pictures of it on the project page from the ship on the title screen.
# Needs a picture of the title screen, 3400x2000 or larger, as its only argument.
set -e
cd "$(dirname "$0")/.."
t=$(mktemp -d)
crop=${2:-760x760+1345+672}
magick "$1" -crop $crop +repage -resize 824x824 -modulate 108,112 $t/ship.png
magick -size 824x824 radial-gradient:'rgba(4,12,6,0)'-'rgba(4,12,6,0.72)' $t/edge.png
magick $t/ship.png $t/edge.png -composite $t/art.png
magick -size 824x824 xc:none -fill white -draw 'roundrectangle 0,0 823,823 185,185' $t/mask.png
magick $t/art.png $t/mask.png -alpha off -compose CopyOpacity -composite $t/tile.png
magick -size 1024x1024 xc:none $t/tile.png -gravity center -compose over -composite -strip tools/icon.png
magick $t/art.png -resize 180x180 -strip pages/assets/apple-touch-icon.png

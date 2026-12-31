#!/bin/zsh
# Takes every picture and the film for the project page from the game itself, into pages/assets.
# Opens the game some twenty times and takes six minutes. Its windows may be covered, and the screen may be locked.
# Every flight is different, so look at shots/pages afterwards, change the numbers below and run it with --encode.
# With names, such as "boss-4 shop", it takes only those again.
set -e
cd "$(dirname "$0")/.."
only=(${@:#--encode})
[[ $1 == --encode ]] || cargo build --release
out=pages/assets
s=shots/pages
mkdir -p $out/voice
# The player's own score and settings stay out of it.
home=$(mktemp -d)
take() { # folder, seconds between pictures (0 for a film), options of the game
  local name=$1 every=$2; shift 2
  (( $#only && ! $only[(Ie)$name] )) && return
  rm -rf "$s/$name"; mkdir -p "$s/$name"
  HOME=$home ./target/release/diastole --mute --shots "$s/$name" --every $every "$@" >"$s/$name.log" 2>&1
}
pic() { # folder/number, name on the page, width, crop
  local crop=()
  [[ -n $4 ]] && crop=(-gravity north -crop $4 +repage)
  magick "$s/${1%/*}/shot-$(printf %04d ${1#*/}).png" $crop -resize "$3x" -quality 82 "$out/$2.webp"
}

if [[ $1 != --encode ]]; then
  for r in 1 2 3 4 5 6 7; do
    take region-$r 1 --demo --god --level $r --kit 2 --quit-after 32
    take boss-$r 0.5 --demo --god --level $r --at boss --kit 1 --quit-after 16
  done
  take bionic 1 --demo --seed 44 --god --world bionic --level 1 --kit 2 --size 1920x1080 --quit-after 26
  # Holding its breath: frames with a teal rim are the ones to choose.
  take breath 0.4 --demo --god --level 7 --at boss --kit 0 --quit-after 30
  take shop 1 --level 4 --at shop --kit 1 --nectar 1480 --press 2:accept,4:right,4.4:right,4.8:right,7:down --quit-after 9
  take scores 1 --press 2:down,2.2:down,2.4:down,2.6:down,3:accept --quit-after 9
  take title 1 --size 3400x2000 --bare --press 60:down --quit-after 6
  take film-1 0 --demo --god --bare --level 1 --kit 2 --size 1280x720 --quit-after 32
  take film-4 0 --demo --god --bare --level 4 --at boss --kit 2 --size 1280x720 --quit-after 18
  take film-7 0 --demo --god --bare --level 7 --kit 2 --size 1280x720 --quit-after 32
fi

# The bionic picture can also be regenerated on its own in a fresh checkout.
if (( ! $#only || $only[(Ie)bionic] )); then
  pic bionic/22 bionic 1440
  if (( $#only == 1 )); then exit 0; fi
fi
pic region-1/27 jungle 1440; pic region-2/25 swamp 1440; pic region-3/17 reef 1440
pic region-4/19 desert 1440; pic region-5/19 mountains 1440; pic region-6/21 trench 1440; pic region-7/27 lava 1440
pic boss-1/29 sunmaw 900 1620x1080+150+0; pic boss-2/18 palecap 900 1620x1080+150+0; pic boss-3/19 lotus 900 1620x1080+150+0
pic boss-4/25 oldbones 900 1620x1080+150+0; pic boss-5/19 frostbloom 900 1620x1080+150+0; pic boss-6/22 longchain 900 1620x1080+150+0
pic boss-7/19 heart 1600 1920x835+0+0
pic breath/54 breath 1440; pic shop/6 shop 1440; pic scores/7 scores 1440

# Jungle, desert, lava. The last clip fades into the first, so the film can loop.
clip() { print -- "-framerate 30 -start_number $2 -i $s/film-$1/shot-%04d.png" }
ffmpeg -y -v error ${=$(clip 1 435)} ${=$(clip 4 230)} ${=$(clip 7 700)} ${=$(clip 1 420)} -filter_complex "
  [0]trim=end_frame=150,setpts=PTS-STARTPTS[a];[1]trim=end_frame=150,setpts=PTS-STARTPTS[b];[2]trim=end_frame=150,setpts=PTS-STARTPTS[c];[3]trim=end_frame=15,setpts=PTS-STARTPTS[d];
  [a][b]xfade=duration=0.4:offset=4.6[ab];[ab][c]xfade=duration=0.4:offset=9.2[abc];[abc][d]xfade=duration=0.4:offset=13.8,scale=1280:-2:flags=lanczos,format=yuv420p" \
  -c:v libx264 -preset slow -crf 26 -movflags +faststart -an $out/flight.mp4
magick "$s/film-1/shot-0435.png" -resize 1280x -quality 82 $out/flight.webp

# Lines of the announcer, in a format every browser plays.
for line in $(grep -o 'data-line="[a-z0-9_]*"' pages/index.html | cut -d'"' -f2); do
  ffmpeg -y -v error -i assets/audio/voice/$line.flac -c:a aac -b:a 96k -movflags +faststart $out/voice/$line.m4a
done

# What a link to the page looks like when shared.
magick "$s/film-4/shot-0360.png" -resize 1200x -gravity center -crop 1200x630+0+0 +repage \
  \( -size 1200x630 'gradient:rgba(8,12,8,0)-rgba(8,12,8,0.92)' \) -composite \
  -gravity southwest -fill '#f1ecda' -font '/System/Library/Fonts/Avenir Next Condensed.ttc' -pointsize 140 -annotate +56+84 'DIASTOLE' \
  -fill '#ffb84d' -font '/System/Library/Fonts/Avenir Next.ttc' -pointsize 32 -annotate +62+48 'Fly between two heartbeats, over a living world.' \
  -strip -define png:compression-level=9 $out/social-preview.png
ls -la $out | awk '{ print $5, $9 }'

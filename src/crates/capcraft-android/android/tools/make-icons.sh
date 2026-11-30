#!/usr/bin/env bash
# Rebuilds PRIME CRAFT's launcher icons from the owner's master logo.
#
#   tools/make-icons.sh path/to/prime-craft-logo.png
#
# The master is the blue play/film-strip glyph on a light rounded-square tile.
# The glyph is cut out of that tile with a soft alpha ramp, then placed on the
# shapes Android wants: a white rounded square (legacy ic_launcher), a white
# circle (ic_launcher_round) and a transparent adaptive foreground, where it
# keeps the master's proportions inside the 72dp safe zone.
#
# Needs ImageMagick (`convert`) and python3. The outputs are committed, so a
# build never runs this.
set -euo pipefail

master=${1:?the master logo: a square PNG or JPEG, at least 256x256}
[ -f "$master" ] || { echo "no such logo: $master" >&2; exit 1; }

here=$(cd "$(dirname "$0")" && pwd)
res=$here/../app/src/main/res
root=$(cd "$here/../../../../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The glyph's share of the master tile, measured on the owner's logo: the
# artwork fills 48.7% of the tile's width and 52.7% of its height, centred.
glyph_bbox=109x118+73+69   # width x height + x + y, in the 256x256 master
glyph_w=0.487
glyph_h=0.527

# Alpha for the glyph: the tile is near-white, so how far a pixel strays from
# white is how much of it is ink. A soft ramp keeps the anti-aliased edges, and
# the alpha is eroded a little because the JPEG leaves a white fringe around
# the ink that would otherwise sit on top of a coloured background.
cut_out() {
  local width=$1 out=$2
  local height
  height=$(python3 -c "print(max(1, round($width*$glyph_h/$glyph_w)))")
  convert "$master" -crop "$glyph_bbox" +repage -resize "${width}x${height}!" \
    -depth 8 rgba:"$work/g.rgba"
  python3 - "$work/g.rgba" "$width" "$height" <<'PY'
import sys
path, w, h = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
d = bytearray(open(path, 'rb').read())
alpha = [0.0] * (w * h)
for i in range(0, len(d), 4):
    dev = max(255 - d[i], 255 - d[i + 1], 255 - d[i + 2]) / 255.0
    alpha[i // 4] = 0.0 if dev < 0.06 else (1.0 if dev > 0.30 else (dev - 0.06) / 0.24)
# Erode: an output pixel keeps only what every neighbour within radius 2
# shares. Two pixels at 512 is invisible once downscaled, and it is what
# removes the white fringe the JPEG leaves around the ink.
radius = 2
eroded = [0.0] * (w * h)
for y in range(h):
    for x in range(w):
        best = 1.0
        for dy in range(-radius, radius + 1):
            yy = y + dy
            if yy < 0 or yy >= h:
                best = 0.0
                break
            for dx in range(-radius, radius + 1):
                xx = x + dx
                if xx < 0 or xx >= w:
                    best = 0.0
                    break
                v = alpha[yy * w + xx]
                if v < best:
                    best = v
        eroded[y * w + x] = best
for i in range(w * h):
    d[i * 4 + 3] = int(eroded[i] * 255)
open(path, 'wb').write(d)
PY
  convert -size "${width}x${height}" -depth 8 rgba:"$work/g.rgba" -strip "PNG32:$out"
}

# One high-resolution cut-out, downscaled per density: crisper edges than
# cutting out at 48px, and the fringe erodes once, not five times.
cut_out 512 "$work/glyph.png"
identify -format 'glyph %wx%h\n' "$work/glyph.png"

# --- legacy icons: the whole tile, square and round ------------------------
for pair in mdpi:48 hdpi:72 xhdpi:96 xxhdpi:144 xxxhdpi:192; do
  d=${pair%%:*}; s=${pair##*:}
  w=$(python3 -c "print(round($s*$glyph_w))")
  r=$(python3 -c "print(round($s*0.225))")
  convert "$work/glyph.png" -resize "${w}x" "$work/small.png"
  mkdir -p "$res/mipmap-$d"
  # The tile's own corner radius is about 22.5% of its width.
  convert -size "${s}x${s}" xc:none -fill white \
    -draw "roundrectangle 0,0,$((s - 1)),$((s - 1)),$r,$r" \
    "$work/small.png" -gravity center -composite \
    -strip "PNG32:$res/mipmap-$d/ic_launcher.png"
  # The perimeter point sets the radius: half the icon, from the centre.
  convert -size "${s}x${s}" xc:none -fill white \
    -draw "circle $((s / 2)),$((s / 2)) $((s / 2)),0" \
    "$work/small.png" -gravity center -composite \
    -strip "PNG32:$res/mipmap-$d/ic_launcher_round.png"
done

# --- adaptive foreground: 108dp canvas, glyph transparent around it -------
# A launcher may scale the foreground down by as much as 72/108, so the
# artwork stays inside that safe zone. The monochrome layer is the same
# artwork in one colour, which Android tints (themed icons, Android 13+).
convert "$work/glyph.png" -fill black -colorize 100 "$work/mono.png"
for pair in mdpi:108 hdpi:162 xhdpi:216 xxhdpi:324 xxxhdpi:432; do
  d=${pair%%:*}; s=${pair##*:}
  w=$(python3 -c "print(round($s*$glyph_w))")
  convert "$work/glyph.png" -resize "${w}x" \
    -background none -gravity center -extent "${s}x${s}" -strip \
    "PNG32:$res/mipmap-$d/ic_launcher_foreground.png"
  convert "$work/mono.png" -resize "${w}x" \
    -background none -gravity center -extent "${s}x${s}" -strip \
    "PNG32:$res/mipmap-$d/ic_launcher_monochrome.png"
done

# --- the README's copy of the owner's logo --------------------------------
convert "$master" -resize 512x512 -unsharp 0x0.6 -strip -quality 95 \
  "$root/docs/images/prime-craft-512.png"

echo "PRIME CRAFT icons rebuilt in $res"

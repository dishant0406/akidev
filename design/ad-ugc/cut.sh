#!/bin/sh
# Cuts the simulator recordings and the voice files into the clips the film uses.
# Run from design/ad-ugc. It writes into video/assets.
set -e
OUT=video/assets
mkdir -p $OUT
B=rec/b-library-continue.mov
C=rec/c-download.mov
SIZE="scale=830:1804"
ENC="-an -c:v libx264 -crf 18 -pix_fmt yuv420p -movflags +faststart"

# cut <source> <start> <length> <speed> <name> [extra filter]
cut() {
  # The recordings drop frames while the screen is still, so fps=30 comes first: it makes the frame times even.
  ffmpeg -v error -y -i $1 -vf "fps=30,trim=start=$2:duration=$3,setpts=(PTS-STARTPTS)/$4,${6}$SIZE,fps=30" $ENC $OUT/$5.mp4
}

cut $B 64.0 11.5 2.207 reader        # taps that only hide and show the bars, then a scroll
cut $B 28.8 3.6  3     lib-scroll    # the Library, scrolled
cut $B 40.9 0.9  1     lib-tap       # the Library, before the tap on a series
# The series page shows the name of the source. This blurs that chip.
cut $B 47.7 1.2  1.33  series "split[a][b];[b]crop=360:90:690:960,boxblur=18[c];[a][c]overlay=690:960,"
cut $B 49.7 1.0  1     place         # the reader, open at the page the reader left
cut $C 11.8 3.4  1.8   dl            # long press on a chapter, then Download

# The last frame of the download recording shows the "Downloaded" mark.
ffmpeg -v error -y -i $C -vf "scale=830:1804" -update 1 $OUT/downloaded.png   # each frame overwrites the file, so the last one stays

# The made-up manga site, recorded in the simulator's own Safari (site/ is served by the "ad-site" preview entry).
# The address bar shows a local name, so each page clip blurs that text.
D=rec/d-site.mov
BLUR="split[a][b];[b]crop=700:195:252:2395,boxblur=20[c];[a][c]overlay=252:2395"
cut $D 3.95  0.90 1.2   site  "$BLUR,"                    # the reader scrolls, the "install" sheet jumps up
cut $D 11.05 0.45 1     ad1   "$BLUR,"                    # a tap on the close mark opens an ad tab
cut $D 22.65 0.40 1     ad2   "$BLUR,"                    # a tap there opens the next one
cut $D 29.05 0.40 1     ad3   "$BLUR,"
cut $D 81.45 2.30 1     tabs  "$BLUR:enable='lt(t,0.3)',"  # the tab view opens: "20 Tabs". The blur stops when the bar is gone.
cut $D 87.9  2.8  1.931 tabs2                             # the reader scrolls through the tabs

# The face clips come from the avatar model at 720x1280 and 24 fps, so they are scaled to the film size here.
# The hook plays 2% faster, so its last word ends before the cut. Its voice gets the same speed below.
ffmpeg -v error -y -i eleven/face1.mp4 -vf "setpts=PTS/1.02,scale=1080:1920:flags=lanczos,fps=30" $ENC $OUT/face1.mp4
ffmpeg -v error -y -i eleven/face2.mp4 -vf "scale=1080:1920:flags=lanczos,fps=30" $ENC $OUT/face2.mp4
# The phone frame and the two fonts are the ones the website and the store pictures use.
cp ../launch-video/video/assets/frame/iphone17-flat.png $OUT/frame.png
mkdir -p $OUT/fonts && cp ../../apps/web/src/assets/fonts/katagami-sans-wght.woff2 ../../apps/web/src/assets/fonts/allo-wght.woff2 $OUT/fonts/
sips -z 512 512 ../../apps/manga-ios/App/Assets.xcassets/AppIcon.appiconset/icon.png --out $OUT/icon.png >/dev/null

# One sound track: the five voice parts (eleven/own, the owner's own voice), small sounds where the sheet and the ad tabs appear, and light music under all of it.
# Each part gets the speed that makes it end with its scene: 0% to 5% faster. The face clips were made from vo1b and vo3b, so those two parts must stay in step with the picture.
# One fixed gain for each voice part brings it to -17 LUFS (measured with ebur128). A gain that moves in time changed the first word.
# The music (eleven/music.mp3, -12.6 LUFS as made) sits about 20 dB under the voice. The last limiter stops the sum from clipping.
A="aresample=48000,aformat=channel_layouts=stereo"
pop() { echo "sine=f=$2:d=0.08,afade=t=out:st=0.02:d=0.06,volume=0.22,adelay=$1:all=1,$A"; }
ffmpeg -v error -y -i eleven/own/vo1b.mp3 -i eleven/own/vo2b.mp3 -i eleven/own/vo3b.mp3 -i eleven/own/vo4a.mp3 -i eleven/music.mp3 -filter_complex "
[0:a]atempo=1.02,atrim=0:5.30,asetpts=PTS-STARTPTS,volume=2.3dB,$A[a1];
[1:a]atrim=0.05:6.0875,asetpts=PTS-STARTPTS,atempo=1.05,volume=6.9dB,$A[a2];
[2:a]atrim=0:3.85,asetpts=PTS-STARTPTS,volume=4.2dB,$A[a3];
[3:a]atrim=0:13.22,asetpts=PTS-STARTPTS,atempo=1.044,volume=4.0dB,$A[a4];
[3:a]atrim=13.73:19.68,asetpts=PTS-STARTPTS,atempo=1.044,volume=2.5dB,$A[a5];
[a1][a2][a3][a4][a5]concat=n=5:v=0:a=1,alimiter=limit=0.84:level=disabled[voice];
$(pop 5760 620)[p1];$(pop 6170 700)[p2];$(pop 6620 780)[p3];$(pop 7020 860)[p4];$(pop 26050 1040)[p5];
[4:a]volume=-24.5dB,afade=t=in:d=0.4,afade=t=out:st=33.2:d=0.4,$A[music];
[voice][p1][p2][p3][p4][p5][music]amix=inputs=7:normalize=0,alimiter=limit=0.89:level=disabled,atrim=0:33.6,apad=whole_dur=33.6[out]" -map "[out]" -c:a pcm_s16le $OUT/sound.wav

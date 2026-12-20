// The picture an iPhone or iPad shows while the installed app starts. iOS takes one picture for
// each screen size, so there is one file in public/splash for each line here: the width and the
// height in pixels, and how many pixels make one CSS pixel. Portrait only.
const SCREENS: [width: number, height: number, ratio: number][] = [
  [1320, 2868, 3],
  [1206, 2622, 3],
  [1290, 2796, 3],
  [1179, 2556, 3],
  [1284, 2778, 3],
  [1170, 2532, 3],
  [1125, 2436, 3],
  [1242, 2688, 3],
  [828, 1792, 2],
  [1242, 2208, 3],
  [750, 1334, 2],
  [2048, 2732, 2],
  [1668, 2388, 2],
  [1640, 2360, 2],
  [1620, 2160, 2],
  [1536, 2048, 2],
];

export const SPLASH_IMAGES = SCREENS.map(([width, height, ratio]) => ({
  url: `/splash/${width}x${height}.png`,
  media: `(device-width: ${width / ratio}px) and (device-height: ${height / ratio}px) and (-webkit-device-pixel-ratio: ${ratio}) and (orientation: portrait)`,
}));

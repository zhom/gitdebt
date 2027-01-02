import { sheetWithout } from "@/lib/label-cut";
import type { Box } from "@/lib/trace-marks";

/** The clip path that opens the gaps of `lib/label-cut.ts`. Lines take it with
 *  `clipPath={cutBy(id)}`. */
export function LabelCut({
  id,
  width,
  height,
  boxes,
}: {
  id: string;
  width: number;
  height: number;
  boxes: Box[];
}) {
  return (
    <defs>
      <clipPath id={id} clipPathUnits="userSpaceOnUse">
        <path d={sheetWithout(width, height, boxes)} clipRule="evenodd" />
      </clipPath>
    </defs>
  );
}

export const cutBy = (id: string) => `url(#${id})`;

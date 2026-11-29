import { IOS_APP_ID } from "@/constants/site";

// iPhone reads this file (through Apple) to learn which links on this host open the app. No redirect, no .json.
export function GET() {
  return Response.json({
    applinks: { details: [{ appIDs: [IOS_APP_ID], components: [{ "/": "/add" }, { "/": "/add-source" }] }] },
  });
}

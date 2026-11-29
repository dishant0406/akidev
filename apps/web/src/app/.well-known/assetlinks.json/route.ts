import { ANDROID_CERT_SHA256, ANDROID_PACKAGE } from "@/constants/site";

// Android reads this file to check that the app may open links on this host.
export function GET() {
  return Response.json([
    {
      relation: ["delegate_permission/common.handle_all_urls"],
      target: { namespace: "android_app", package_name: ANDROID_PACKAGE, sha256_cert_fingerprints: [ANDROID_CERT_SHA256] },
    },
  ]);
}

#!/usr/bin/env bash
# Fails (exit 1) when app code sends an analytics event with a string name instead of a generated function.
# Run it from anywhere: bash content/analytics/check-events.sh
# Only the generated files and the wrapper that holds each platform's one send function may use the raw calls.

cd "$(dirname "$0")/../.." || exit 1

found=$(
  {
    grep -rnE 'Analytics\.(track|screen)\(|analyticsScreen\("|PostHogSDK\.shared\.(capture|screen)\(' apps/manga-ios --include='*.swift' \
      | grep -v 'Sources/AkiAnalytics/'
    grep -rnE 'Analytics\.(track|screen|enter)\(|TrackScreen\("|PostHog\.(capture|screen)\(' apps/manga-android --include='*.kt' \
      | grep -v '/analytics/Analytics.kt' | grep -v '/analytics/AnalyticsEvents.kt'
    grep -rnE '(^|[^A-Za-z_.])track\(' apps/web/src --include='*.ts' --include='*.tsx' \
      | grep -v 'src/lib/analytics.ts' | grep -v 'src/lib/analytics-events.ts'
    grep -rnE 'analytics::(capture|screen)\(' apps/desktop/src --include='*.rs' \
      | grep -v 'src/analytics.rs' | grep -v 'src/analytics_events.rs'
  } 2>/dev/null
)

if [ -n "$found" ]; then
  echo "$found"
  echo "check-events: send events through the generated functions (see CLAUDE.md, Analytics)."
  exit 1
fi
echo "check-events: no event is sent with a string name outside the wrappers"

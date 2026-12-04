#!/usr/bin/env bash
#
# Sets the zone's bot rules and its rate limit. Safe to run again: it replaces the zone's custom
# rules and rate-limit rules.
#
# Requires: `cf auth login` already done, and the akidev.live zone on this account.
#
#   DRY_RUN=1 ./scripts/cloudflare-bots.sh    # validate the rules without applying them
#
# Why these rules (PostHog, 20 to 21 November 2026): one crawler that runs JavaScript opened about
# 20,000 different /watch pages, each once, with no referrer. More bursts followed. Every page it
# opened made the server do work.
#
#   watch pages     A person usually reaches /watch from a page of the site, so it has a referrer.
#                   A visit with none gets Cloudflare's managed challenge. A real browser passes it
#                   without a click. Known good crawlers (Google and so on) are left alone.
#   scraper tools   Command-line and library clients (curl, python-requests, and so on) asking for the
#                   site's pages get the same challenge. The apps are not affected: they call
#                   api.$ZONE and sources.$ZONE, and these rules are only for the site's own host.
#   crawlers        Model-training and marketing crawlers (meta-externalagent, SemrushBot, Reflectionbot,
#                   ElevenlabsCrawler) made about half of the zone's requests in a day. They are blocked.
#                   facebookexternalhit stays allowed: it makes the link preview of an ad's page.
#   rate limit      The API answers one address at most 100 requests in 10 seconds. A page makes
#                   about ten, so a person never meets the limit. Pictures are left out.
#
# Bot Fight Mode is left off on purpose: it covers the whole zone and cannot skip the API, and the
# apps call the API with their own user agent.

set -euo pipefail

ZONE="${ZONE:-akidev.live}"
SITE="${SITE_HOST:-$ZONE}"
API="${API_HOST:-api.$ZONE}"

CUSTOM="$(cat <<JSON
[
  {
    "action": "managed_challenge",
    "description": "Watch pages opened with no referrer: a crawler, not a person following a link",
    "expression": "(http.host eq \"$SITE\" and starts_with(http.request.uri.path, \"/watch/\") and http.referer eq \"\" and not cf.client.bot)",
    "enabled": true
  },
  {
    "action": "managed_challenge",
    "description": "Scraping tools asking for the site's pages",
    "expression": "(http.host eq \"$SITE\" and not cf.client.bot and (lower(http.user_agent) contains \"curl/\" or lower(http.user_agent) contains \"python-requests\" or lower(http.user_agent) contains \"python-urllib\" or lower(http.user_agent) contains \"go-http-client\" or lower(http.user_agent) contains \"scrapy\" or lower(http.user_agent) contains \"headlesschrome\" or lower(http.user_agent) contains \"wget/\" or lower(http.user_agent) contains \"aiohttp\" or lower(http.user_agent) contains \"node-fetch\" or lower(http.user_agent) contains \"axios/\"))",
    "enabled": true
  },
  {
    "action": "block",
    "description": "Model-training and marketing crawlers",
    "expression": "(lower(http.user_agent) contains \"meta-externalagent\" or lower(http.user_agent) contains \"semrushbot\" or lower(http.user_agent) contains \"reflectionbot\" or lower(http.user_agent) contains \"elevenlabscrawler\")",
    "enabled": true
  }
]
JSON
)"

LIMIT="$(cat <<JSON
[
  {
    "action": "block",
    "description": "API: more than 100 requests in 10 seconds from one address",
    "expression": "(http.host eq \"$API\" and starts_with(http.request.uri.path, \"/v1/\") and not starts_with(http.request.uri.path, \"/v1/img\"))",
    "enabled": true,
    "ratelimit": { "characteristics": ["cf.colo.id", "ip.src"], "period": 10, "requests_per_period": 100, "mitigation_timeout": 10 }
  }
]
JSON
)"

echo "Zone: $ZONE ($SITE, $API)"

if [ -n "${DRY_RUN:-}" ]; then
  cf rulesets entrypoint update http_request_firewall_custom -z "$ZONE" --name "Akidev bot rules" --rules "$CUSTOM" --validate-only true -q > /dev/null
  cf rulesets entrypoint update http_ratelimit -z "$ZONE" --name "Akidev rate limit" --rules "$LIMIT" --validate-only true -q > /dev/null
  echo "The rules are valid. Nothing was changed."
  exit 0
fi

cf rulesets entrypoint update http_request_firewall_custom -z "$ZONE" --name "Akidev bot rules" --rules "$CUSTOM" -q > /dev/null
echo "==> Bot rules set"
cf rulesets entrypoint update http_ratelimit -z "$ZONE" --name "Akidev rate limit" --rules "$LIMIT" -q > /dev/null
echo "==> Rate limit set"

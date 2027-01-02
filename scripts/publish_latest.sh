#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# Put the packages of one commit in the release "latest" on GitHub.
#
# Usage: publish_latest.sh FILE...
#
# The script needs GH_TOKEN, GITHUB_REPOSITORY and GITHUB_SHA.
set -euo pipefail

# Two merges can be built at the same time. Only the newer one must publish its files.
if [ "$(gh api "repos/$GITHUB_REPOSITORY/commits/main" --jq .sha)" != "$GITHUB_SHA" ]; then
  echo "Main has a newer commit, which publishes the files."
  exit 0
fi

# The license needs the source.
notes="Development build of commit $GITHUB_SHA. It is not a stable release. The license is the AGPL-3.0-only. You can get the [complete source code](https://github.com/$GITHUB_REPOSITORY/tree/$GITHUB_SHA) without charge."
if gh release view latest > /dev/null 2>&1; then
  gh api --silent -X PATCH "repos/$GITHUB_REPOSITORY/git/refs/tags/latest" -f sha="$GITHUB_SHA" -F force=true
  gh release edit latest --prerelease --notes "$notes"
else
  gh release create latest --prerelease --target "$GITHUB_SHA" --title "Latest build" --notes "$notes"
fi
gh release upload latest "$@" --clobber

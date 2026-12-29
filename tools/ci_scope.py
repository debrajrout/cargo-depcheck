"""Only skip Rust jobs when the complete change is known to be documentation."""

import os
from pathlib import Path
import re
import subprocess


DOCUMENT = re.compile(
    rb"(?:README|CHANGELOG|CONTRIBUTING|CODE_OF_CONDUCT|FAQ|RELEASING|ROADMAP|SECURITY|SUPPORT)\.md"
    rb"|docs/(?:[A-Za-z0-9_./-]+\.md|assets/[A-Za-z0-9_-]+\.svg)"
    rb"|docs-site/src/content/docs/[A-Za-z0-9_/-]+\.mdx?"
)


def docs_only(base, pr_head=""):
    # Check the merged tree and the entire PR, even if the last commit is docs.
    # Treat renames as delete/add so both paths must qualify.
    ranges = [f"{base}..HEAD"]
    if pr_head:
        ranges.append(f"{base}...{pr_head}")
    for revisions in ranges:
        try:
            paths = subprocess.check_output(
                ["git", "diff", "--no-renames", "--name-only", "-z", revisions, "--"]
            )
        except subprocess.CalledProcessError:
            return False
        if not paths or not paths.endswith(b"\0"):
            return False
        if not all(DOCUMENT.fullmatch(path) for path in paths[:-1].split(b"\0")):
            return False
    return True


if __name__ == "__main__":
    skip = docs_only(os.environ["BASE"], os.environ["PR_HEAD"])
    with Path(os.environ["GITHUB_OUTPUT"]).open("a") as output:
        print(f"docs_only={str(skip).lower()}", file=output)
    with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a") as summary:
        print("Documentation only. Skipping Rust jobs and keeping package checks."
              if skip else "Running full CI. Changes are mixed, non-docs or unknown.",
              file=summary)

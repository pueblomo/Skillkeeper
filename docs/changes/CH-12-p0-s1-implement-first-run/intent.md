---
id: CH-12-p0-s1-implement-first-run
stage: intent
status: draft
---

# First-run identity, authentication and owner authorization

## Problem
"As a self-hoster, I can safely create an account and access only my own data." (issue #2)

Today there is no database, no account and no login. The README says the build must not store personal data.

## Who is affected
The self-hoster running the container, and every later feature that needs to know who owns a record.

## What better looks like
- On a fresh install, the person who configured the server creates the one account. Nobody else can.
- They sign in and out. Sessions expire. Signing out revokes the session.
- Without a session the API refuses. The owner always comes from the session.
- One user cannot see or change another user's records, proven by tests.

## Out of scope
Public registration, user management, password change or reset, OIDC, learning features.

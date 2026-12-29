# Security

## What is protected against

| Threat | Defence |
| --- | --- |
| Other machines | The API listens on 127.0.0.1 only |
| Websites you visit | `Host` and `Origin` checks, no CORS permission, `SameSite=Strict` |
| Other users and sandboxed programs on this computer | Pairing, and files only you can read |
| A script injected into the interface | It cannot read the credential, though it can use it while the page is open |
| Someone who gets a copy of the database | It holds hashes of tokens, not tokens. It does hold your chats. |

**Not protected against:** programs running as you, outside a sandbox. They can
read your files, so they can read the database or pair themselves. Nothing the
API does can prevent that.

## Pairing

1. `jarvis-api pair` creates a random code and prints it. It writes to the
   database directly, so being able to run it proves you are the user. The
   running API never prints a code, so none ends up in its log.
2. The client sends the code to `POST /api/auth/pair`.
3. The API uses up the code and issues a token.

A code has 40 random bits, works once, lasts five minutes, and stops working
after five wrong guesses. Only the newest code is valid.

## Tokens

A token is 256 bits from the operating system's random number generator. The
database keeps its SHA-256 hash. Access ends 14 days after the last use, 90 days
after pairing, or when revoked, whichever is first. Every request checks, so
revoking takes effect at once. Replies already streaming are cut off, and their
generation stopped, within about a second.

| `delivery` | Meant for | How the token travels |
| --- | --- | --- |
| `cookie` | Browsers | `HttpOnly`, `SameSite=Strict` cookie for `/api`. Never in the response body. |
| `token` | Native apps | Once, in the response body, then `Authorization: Bearer` |

To use the API from a script, get a code and send:

```json
{"code": "XXXX-XXXX", "name": "My script", "delivery": "token"}
```

## Requests

Checks run in this order, before a body is read:

1. `Host` must be loopback and `Origin`, if present, must be allowed: otherwise
   403 `forbidden`. A valid token does not excuse a foreign origin.
2. The token must be valid: otherwise 401 `unauthorized`. The reason is not
   given. If the database cannot be read, the request fails.

Routes are private unless put in the `public` router in `app.rs`. Those are
`/health`, which says only that JARVIS is running, and pairing itself.

There are no CORS headers. The interface uses its own origin through a proxy,
and preflight requests from anywhere else are refused.

## Actions on this computer

A model can be wrong, or be misled by a file name or window title. So it never
gets a shell, only the tools in `crates/jarvis-agent/src/call.rs`:

- Arguments are parsed into types. Unknown tools, fields and values are refused.
- Programs are fixed in the code and started without a shell. Nothing uses
  `sudo`, and only the user's own services can be controlled.
- Paths must be visible files inside the user's folders, or `JARVIS_FILE_ROOTS`.
  Hidden files, `..` and links leading out are refused. Nothing is overwritten,
  and deleting means moving to the trash.
- Services that the desktop session depends on cannot be touched.

| Risk | Examples | Asked by the model | Asked by a button |
| --- | --- | --- | --- |
| Read-only | Hardware, windows, file search | Runs | Runs |
| Reversible | Volume, starting an app, switching workspace | Runs | Runs |
| Reversible but sensitive | Wi-Fi, unmuting the microphone, creating or moving files, starting a service | Needs approval | Runs |
| Destructive | Closing windows, quitting apps, stopping services, trash | Needs approval | Needs approval |

The approval prompt is written by the API, not by the model, and names what is
affected. It is good for one run, ends after two minutes or when the reply is
stopped, and is void if the windows it was about have changed.

`JARVIS_TOOLS` limits everyone: `read-only` refuses every change, `off` refuses
looking as well.

The audit log keeps what was done, when, for whom and how it ended, for 90 days,
even if the chat is deleted. It holds app names, service names and the paths of
file actions, but not results, window titles, search words or notification
texts.

**Any paired device can approve.** Approval protects against the model, not
against someone who has the credential of a paired device.

## Android and Windows clients

They can pair as they are, with `delivery: "token"`, and should keep the token
in Android Keystore-backed storage or Windows Credential Manager.

A phone cannot reach the API yet, on purpose. Before listening on a network:

- Use TLS. Tokens and chats must never cross a network unencrypted.
- Have the client check the server's certificate during pairing, for example
  with a QR code holding the code and the certificate's fingerprint. A
  short code alone does not stop someone in the middle.
- Limit pairing attempts per address, so that others on the network cannot keep
  using up your codes.
- Replace the loopback `Host` check with an explicit list of names, not nothing.

## Known limits

- Browsers share cookies between ports. Another server on `localhost` that you
  open in the same browser receives the cookie if the browser requests a path
  under `/api` from it. Only run local servers you trust, or keep JARVIS in its
  own browser profile. The desktop app will not have this problem.
- The cookie has no `Secure` flag, because the connection is plain HTTP inside
  this machine and some browsers would then drop it.
- A local program can use up a pairing code by guessing wrongly five times. That
  is a nuisance and gives no access.
- File checks and actions are separate steps. Another program running as you
  could swap a folder for a link in between.
- The database is not encrypted.

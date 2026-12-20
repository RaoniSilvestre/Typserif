## Before you update

- **Back up your data first.** This version adds columns and tables to the database when it starts. See [updates and backups](https://sudotea.github.io/Typserif/self-hosting/updates-and-backups/).
- This release includes 2.5.3, which was not published on its own. It fixes several security problems. Please update soon, above all if your server allows public registration together with single sign-on or email codes.
- Single sign-on and directory sign-in no longer connect to an existing account whose email was never verified. Those people reset their password once, or an administrator confirms their address. Accounts that are already connected keep working. See [who gets in](https://sudotea.github.io/Typserif/self-hosting/sign-in/#who-gets-in).
- Resetting a forgotten password, a temporary password and an administrator's **Sign out everywhere** now also delete the account's app passwords and API keys. Create new ones afterwards.
- Log lines look different. Set `LOG_FORMAT=full` if a tool reads your logs.

## Additions

- An [API](https://sudotea.github.io/Typserif/api/) to create, edit and review documents and projects, upload files, and pull and push Git. Off until an administrator allows it in **Site Settings → API Access** (d090942)
- Connect apps with a one-time code instead of copying a key (3e87572, 726696b)
- [Typserif MCP](https://sudotea.github.io/Typserif/guide/mcp/) connects Claude, ChatGPT, Gemini and others to your documents (f4d3cb7)
- Connected apps show at the top of the editor while they edit, and you can follow them (c412450)
- Select items in the drive by dragging a box around them (873ad19)
- People can register through a sign-in provider such as Keycloak, even when public registration is off, by oskardotglobal in #80 (d78c148, 4f8d8ac)
- `SSO_REGISTRATION_PROVIDER`, `SSO_AUTO_CREATE_ACCOUNTS` and a registration URL for each provider (d78c148)

## Improvements

- Large documents load only the pages near the view, so decks with hundreds of slides open and scroll faster, started by oskardotglobal in #78 (ac713d7, a1bf464)
- Large images no longer slow down drive thumbnails (398f4be)
- Easier to read server logs (5b29e35)
- The starter homepage links to Typserif MCP and the Discord (f0b0daf)

## Fixes

- LaTeX documents no longer crash when they open, by Eryc123Y in #82 (2127810)
- Menus open above the find bar (d32ebf8)
- A failed WebDAV move no longer puts files in the trash (b987bc8)

## Security

- Single sign-on and email codes no longer give access to an account that someone else registered with your email address (9de1a17)
- Resetting a password ends all access, including app passwords and API keys (9de1a17)
- Changing where a backup goes asks for its password or secret key again (f4dfcb1)
- S3 backups cannot be pointed at private addresses through redirects or misleading addresses (f4dfcb1)
- Cleaned SVGs no longer keep comments and processing instructions (4da3ba8)

**Full Changelog**: https://github.com/sudotea/Typserif/compare/2.5.2...2.5.4

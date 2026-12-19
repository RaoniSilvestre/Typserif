This release fixes several security problems. Please update soon, above all if your server allows public registration together with single sign-on or email codes.

## Before you update

- Single sign-on and directory sign-in no longer connect to an existing account whose email was never verified. Those people reset their password once, or an administrator confirms their address. Accounts that are already connected keep working. See [who gets in](https://sudotea.github.io/Typserif/self-hosting/sign-in/#who-gets-in).
- Resetting a forgotten password, a temporary password and an administrator's **Sign out everywhere** now also delete the account's app passwords and API keys. Create new ones afterwards.

## Security

- Single sign-on and email codes no longer give access to an account that someone else registered with your email address (9de1a17)
- Resetting a password ends all access, including app passwords and API keys (9de1a17)
- Changing where a backup goes asks for its password or secret key again (f4dfcb1)
- S3 backups cannot be pointed at private addresses through redirects or misleading addresses (f4dfcb1)
- Cleaned SVGs no longer keep comments and processing instructions (4da3ba8)

## Additions

- People can register through a sign-in provider such as Keycloak, even when public registration is off (d78c148, 4f8d8ac)
- `SSO_REGISTRATION_PROVIDER`, `SSO_AUTO_CREATE_ACCOUNTS` and a registration URL for each provider (d78c148)

## Fixes

- LaTeX documents and projects open again instead of showing an error (2127810)
- Moving a file or folder over WebDAV no longer puts it in the trash when the move cannot work (b987bc8)

**Full Changelog**: https://github.com/sudotea/Typserif/compare/2.5.2...2.5.3

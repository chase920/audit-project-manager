# Security Policy

## Sensitive data
Do not commit real audit documents, customer information, account data, project databases, credentials, access tokens, production SQL connection strings, or private keys.

Use synthetic fixtures only. Keep test fixtures small and clearly marked as fictional.

## Reporting
Report security issues privately to the repository owner rather than publishing exploit details in a public issue.

## Engineering requirements
- Validate imported paths and archive entries.
- Apply archive extraction limits.
- Avoid logging document contents or secrets.
- Review and update dependencies.
- Treat file extensions and MIME declarations as untrusted input.

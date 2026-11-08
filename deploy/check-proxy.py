"""Exercise the installed nginx example with synthetic data in the package container."""

import base64
from collections.abc import Iterator
from http.client import HTTPResponse
import hmac
import json
import ssl
import time
import urllib.error
from urllib.parse import quote
import urllib.request
from pathlib import Path

if not Path('/.litecloud-package-check').is_file():
    raise SystemExit('Run this check only in the disposable package container.')

ORIGIN = 'https://litecloud.example.com'
CONTEXT = ssl.create_default_context(
    cafile='/etc/letsencrypt/live/litecloud.example.com/fullchain.pem'
)
CLIENT = urllib.request.build_opener(
    urllib.request.ProxyHandler({}), urllib.request.HTTPSHandler(context=CONTEXT)
)


def totp_code(secret: bytes, counter: int) -> str:
    """Generate a code for the isolated authenticator fixture."""
    hashed = hmac.digest(secret, counter.to_bytes(8, 'big'), 'sha1')
    offset = hashed[-1] & 15
    return str((int.from_bytes(hashed[offset:offset + 4], 'big') & 0x7fffffff) % 1000000).zfill(6)


def request(
    path: str,
    method: str = 'GET',
    body: bytes | Iterator[bytes] | None = None,
    headers: dict[str, str] | None = None,
) -> HTTPResponse:
    """Send a request through the real TLS reverse proxy."""
    outgoing_headers = dict(headers or {})
    outgoing_headers['Host'] = 'litecloud.example.com'
    message = urllib.request.Request(
        'https://127.0.0.1' + path, data=body, method=method, headers=outgoing_headers
    )
    return CLIENT.open(message, timeout=15)


for attempt in range(150):
    try:
        with request('/status.php') as response:
            assert json.load(response)['installed'] is True
        break
    except (urllib.error.URLError, TimeoutError):
        time.sleep(0.1)
else:
    raise SystemExit('The proxied server did not become ready.')

browser_headers = {
    'Content-Type': 'application/json',
    'Origin': ORIGIN,
    'X-LiteCloud-Request': '1',
}
with request(
    '/api/v1/auth/login', 'POST',
    json.dumps({'username': 'fixture', 'password': 'synthetic-package-password'}).encode(),
    browser_headers,
) as response:
    cookie = response.headers['Set-Cookie']
    assert 'Secure' in cookie and 'HttpOnly' in cookie
    browser_headers['Cookie'] = cookie.split(';', 1)[0]

with request(
    '/api/v1/auth/tokens', 'POST', json.dumps({'name': 'Proxy fixture'}).encode(),
    browser_headers,
) as response:
    token = json.load(response)['token']

authorization = 'Basic ' + base64.b64encode(('fixture:' + token).encode()).decode()
for collection in ['/remote.php/dav/files/fixture/', '/remote.php/webdav/']:
    with request(collection, 'HEAD', headers={'Authorization': authorization}) as response:
        assert response.status == 200, 'Android checks its DAV root before completing login'
        assert response.headers['Content-Type'] == 'httpd/unix-directory'
        assert response.read() == b''
size = 2 * 1024 * 1024 + 37
observed_streaming = False


def upload_body() -> Iterator[bytes]:
    """Pause before EOF and require the backend to have received part of the upload."""
    global observed_streaming
    first = 1024 * 1024
    yield b'X' * first
    for attempt in range(150):
        staged = Path('/var/lib/litecloud/data/users').glob('*/temporary/*')
        if any(path.is_file() and path.stat().st_size > 0 for path in staged):
            observed_streaming = True
            break
        time.sleep(0.1)
    assert observed_streaming, 'nginx must forward the upload before receiving the entire body'
    yield b'X' * (size - first)


path = '/remote.php/dav/files/fixture/proxy-check.bin'
with request(path, 'PUT', upload_body(), {'Authorization': authorization}) as response:
    assert response.status == 201
with request(path, headers={'Authorization': authorization, 'Range': 'bytes=123-1122'}) as response:
    assert response.status == 206
    assert response.read() == b'X' * 1000
with request(path, headers={'Authorization': authorization}) as response:
    assert response.read() == b'X' * size

for name in ['key_*.png', '12:30?.txt', 'quote"<>&|.txt', 'slash\\literal.txt', 'name. ', 'CON']:
    encoded = quote(name, safe='')
    with request('/remote.php/dav/files/fixture/' + encoded, 'PUT', name.encode(), {
        'Authorization': authorization, 'If-None-Match': '*',
    }) as response:
        assert response.status == 201
    with request('/api/v1/content?path=' + encoded, headers=browser_headers) as response:
        assert response.read() == name.encode(), 'Unix filenames must remain literal through nginx'
    with request('/remote.php/dav/files/fixture/' + encoded, headers={'Authorization': authorization}) as response:
        assert response.read() == name.encode()

headers = dict(browser_headers)
headers['Origin'] = 'https://untrusted.example.com'
try:
    request('/api/v1/auth/tokens', 'POST', b'{"name":"Denied"}', headers)
except urllib.error.HTTPError as error:
    assert error.code == 403
else:
    raise AssertionError('nginx must preserve the origin check')


def expect_denied(path: str, headers: dict[str, str], status: int) -> None:
    """Require an authorization failure through the installed proxy."""
    try:
        request(path, headers=headers)
    except urllib.error.HTTPError as error:
        assert error.code == status
    else:
        raise AssertionError('This access must be denied: ' + path)


expect_denied('/api/v1/admin/users', browser_headers, 403)
with request('/admin') as response:
    assert response.status == 200 and 'LiteCloud' in response.read().decode()
with request('/api/v1/auth/totp/setup', 'POST', json.dumps({
    'password': 'synthetic-package-password',
}).encode(), browser_headers) as response:
    assert response.headers['Cache-Control'] == 'no-store'
    setup = json.load(response)
encoded_secret = setup['secret']
secret = base64.b32decode(encoded_secret + '=' * (-len(encoded_secret) % 8))
counter = int(time.time()) // 30
code = totp_code(secret, counter)
previous_cookie = browser_headers['Cookie']
with request('/api/v1/auth/totp/confirm', 'POST', json.dumps({
    'code': code,
}).encode(), browser_headers) as response:
    recovery = json.load(response)['recovery_codes']
    assert len(recovery) == 10
    browser_headers['Cookie'] = response.headers['Set-Cookie'].split(';', 1)[0]
assert browser_headers['Cookie'] != previous_cookie, 'MFA must rotate the session'
expect_denied('/api/v1/admin/users', {'Authorization': authorization}, 401)
with request('/api/v1/auth/me', headers=browser_headers) as response:
    assert json.load(response)['can_admin'] is True
with request('/api/v1/admin/users', headers=browser_headers) as response:
    accounts = json.load(response)
    assert any(account['username'] == 'fixture' for account in accounts)
quota_body = json.dumps({'quota': 20 * 1024 ** 3}).encode()
try:
    request('/api/v1/admin/users/fixture/quota', 'PATCH', quota_body, browser_headers)
except urllib.error.HTTPError as error:
    assert error.code == 403
else:
    raise AssertionError('Admin writes must require a fresh second factor')
confirmation_headers = dict(browser_headers)
# The next step is within the authenticator's accepted clock tolerance.
confirmation_code = totp_code(secret, max(counter + 1, int(time.time()) // 30))
confirmation_headers['X-LiteCloud-Admin-Code'] = confirmation_code
with request('/api/v1/admin/users/fixture/quota', 'PATCH', quota_body, confirmation_headers) as response:
    assert response.status == 204
    assert 'Set-Cookie' not in response.headers
try:
    request('/api/v1/admin/users/fixture/quota', 'PATCH', quota_body, confirmation_headers)
except urllib.error.HTTPError as error:
    assert error.code == 403
else:
    raise AssertionError('An admin confirmation code must not be replayed')

login_headers = dict(browser_headers)
del login_headers['Cookie']
with request('/api/v1/auth/login', 'POST', json.dumps({
    'username': 'fixture', 'password': 'synthetic-package-password',
}).encode(), login_headers) as response:
    pending = json.load(response)
    assert pending['two_factor_required'] is True and 'Set-Cookie' not in response.headers
with request('/api/v1/auth/login/totp', 'POST', json.dumps({
    'challenge': pending['challenge'], 'code': recovery[0],
}).encode(), login_headers) as response:
    assert json.load(response)['can_admin'] is True
    browser_headers['Cookie'] = response.headers['Set-Cookie'].split(';', 1)[0]
with request('/api/v1/auth/totp', headers=browser_headers) as response:
    assert json.load(response)['recovery_codes_remaining'] == 9

access_log = Path('/var/log/nginx/litecloud-access.log').read_text(encoding='utf-8')
assert 'proxy-check' not in access_log and token not in access_log
assert 'fixture' not in access_log
assert setup['secret'] not in access_log and recovery[0] not in access_log
assert confirmation_code not in access_log
assert observed_streaming
print('nginx Unix filename round-trip checks passed.')
print('nginx TLS, login, streaming chunked upload, range download and CSRF checks passed.')
print('nginx MFA enrollment, session rotation, recovery login and admin quota checks passed.')

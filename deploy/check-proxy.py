"""Exercise the installed nginx example with synthetic data in the package container."""

import base64
from collections.abc import Iterator
from http.client import HTTPResponse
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

access_log = Path('/var/log/nginx/litecloud-access.log').read_text(encoding='utf-8')
assert 'proxy-check' not in access_log and token not in access_log
assert 'fixture' not in access_log
assert observed_streaming
print('nginx Unix filename round-trip checks passed.')
print('nginx TLS, login, streaming chunked upload, range download and CSRF checks passed.')

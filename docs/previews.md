# File previews

[Français](fr/previews.md)

Navigate the visible file list with the side buttons or arrow keys. Folder
entries are skipped and the image filter can restrict navigation to photos. The
file menu supports renaming, moving, copying and sending a file to trash. After
trashing a file, the preview moves to a neighbouring file. The panel and the
navigation buttons stay in place, including on touchscreens, with a loading
indicator while the preview loads and decodes. Changing files cancels the
previous request. Manual loading applies only to the selected file.

## Automatic and manual previews

Administrators can edit global thresholds under **Administration → Automatic
previews** using the pencil button. Changes require a browser session with 2FA
and a fresh
[admin confirmation](administration.md#confirm-administrative-changes).

| Format      | Default automatic threshold | Maximum configurable threshold |
| ----------- | --------------------------- | ------------------------------ |
| Images      | 20 MiB                      | 100 MiB                        |
| PDF         | 10 MiB                      | 100 MiB                        |
| Text / code | 1 MiB                       | 4 MiB                          |

Zero requires an explicit open every time. Above the threshold, content is
requested only after user confirmation. Settings are read when the workspace
opens. Updates take effect immediately for the admin's session and on page
reload for other sessions.

The browser decodes JPEG, PNG, GIF, WebP, AVIF and BMP. Images over 40 million
pixels require confirmation. Manual loading has a ceiling of 256 MiB for images
and 8 MiB for text. Files outside these limits remain downloadable.

## PDF

The [PDF.js viewer](https://mozilla.github.io/pdf.js/) provides scrolling, text
selection, page navigation, zoom, fit to width and search. It renders visible
pages and uses HTTP Range for the portions it needs. Automatic streaming and
prefetch are disabled. Some PDFs and document-wide searches still require most
or all of the file. The auto-preview threshold is based on full document size.

Each range request uses `If-Match` to avoid mixing versions. Closing the preview
cancels loading and releases the document and worker. PDF scripting, XFA and
external links are disabled. Download password-protected PDFs to open them in
another application. Canvas and image pixel limits bound browser memory use.

## Text and code

TXT, Markdown, HTML, SVG and common source formats display as literal UTF-8
text. [Lowlight](https://github.com/wooorm/lowlight) produces token trees that
Preact renders without injecting markup. The worker stops after five seconds and
unavailable grammars display plain text. The viewer is read-only.

Long text is split into sections of about 100,000 characters to limit DOM and
highlighting work. Switching files or sections stops the old worker. Use the
download action for the complete file.

## Audio and video

Playback always requires user action. Before that action the app requests
neither media bytes nor metadata. [Video.js](https://videojs.org/) supplies
browser controls in English and French, plus seeking, playback rate and video
fullscreen. Decoding uses the browser's native support.

The browser sends HEAD to check session and version, then reads `/api/v1/media`
using HTTP Range and the same browser session. The `etag` parameter pins the
file version and access requires the session cookie. The authenticated media
route serves approved MIME types. Public shares use their own authorized routes.

The server streams bytes without transcoding. The browser controls buffering and
may download small files completely. Closing the viewer removes its source.
Player keyboard shortcuts are independent of file navigation.

Video containers include MP4/M4V, WebM, MOV, OGV, MKV and AVI. Audio containers
include MP3, WAV, Ogg/Opus, FLAC, M4A, AAC and WebM. Actual playback depends on
the codecs available in the browser. Other files remain downloadable. Remote
casting is disabled.

## Assets and deployment

The frontend loads PDF.js, Lowlight and Video.js when needed. Vite Static Copy
packages PDF workers, fonts, CMaps, profiles and codecs locally. The CSP allows
same-origin workers and media, local or in-memory fonts, and WebAssembly for PDF
codecs. The app uses no CDN for previews.

Global Video.js CSS is served locally. Two static internal styles are allowed by
CSP hash, checked by `npm run test:scripts`. Current browsers can use the
player's constructed stylesheets. Bundled notices are in
`licenses/previews.txt`, the distribution docs and the PDF.js resource
directories.

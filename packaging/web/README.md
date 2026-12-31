# The window in the browser

The window of Paxon NT as a page for the browser of a computer (`crates/paxon-web`). It is static
files: the server hands them out and learns nothing of what the window does. The window reaches
its core over `wss://`, through a relay or at the core's own address.

## Build

`packaging/web/build.sh` needs the Rust target `wasm32-unknown-unknown` and `wasm-bindgen` in the
version of `Cargo.lock`; `wasm-opt` (binaryen) makes the program smaller where it is there. It
writes `out/web` and packs it as `out/paxon-web-<version>.tar.gz`:

| File | |
|---|---|
| `index.html`, `newest.js` | lead to the newest version of the protocol |
| `v<N>/` | the page and the program for cores with protocol version N (`proto::VERSION`) |

`check.js` there compiles the program as V8's optimizer does, to find a crash of that compiler
before the browser of a user does.

The workflow "Web page" (`web.yml`, started by hand) makes the same archive and keeps it as a
workflow artifact. Nothing is published by itself.

## Roll out

A core works only with a window of its own protocol version, and the page goes to the folder of
that version by itself. So the folders of all versions lie beside each other:

- Copy the new `v<N>/` beside the older ones. **Never delete an older folder while there are
  cores with that protocol.**
- A new build of the same version replaces its folder as a whole: `paxon_web.js` and
  `paxon_web_bg.wasm` fit only each other.
- `index.html` and `newest.js` come last, and only from the build with the highest N.

```
mkdir new && tar -C new -xzmf paxon-web-<version>.tar.gz
site=/var/www/paxon-window
[ ! -e $site/v<N> ] || mv $site/v<N> old
mv new/v<N> $site/
mv new/index.html new/newest.js $site/
```

`-m` gives the files the time of the roll-out, so that browsers also notice a step back to an
older build (see Caching).

The page needs:

- **HTTPS.** Browsers have the clipboard, notifications and the lock between two tabs only there.
- **An origin of its own**, a subdomain with nothing else on it. The settings and the keys to the
  cores are in the browser's storage, which every page of the same origin can read.
- **404 for a folder that is not there**, not a start page in its place: the page asks for
  `v<N>/` before it goes there.

A core lets pages connect to its own address only from `paxon.app`, its subdomains and
`localhost` (`proto::ws::origin_allowed`). A page from anywhere else reaches cores through a relay
only.

## Headers

| Header | Value |
|---|---|
| `Content-Security-Policy` | as in `index.html`, and `frame-ancestors 'none'`, which works only as a header |
| `Referrer-Policy` | `no-referrer` |
| `X-Content-Type-Options` | `nosniff` |
| `Content-Type` of `.wasm` | `application/wasm`; the browser compiles it while it loads |
| `Content-Encoding` | Brotli or gzip, for the `.wasm` above all: about a third of its size |
| `Cache-Control` | `no-cache` |

If the policy in `index.html` changes, the header has to follow: the browser applies both.

**Caching:** the names of the files carry no hash and stay the same from build to build.
`no-cache` lets the browser keep them but ask each time, and `304 Not Modified` answers that. A
long `max-age` would mix files of two builds; it is only for names with a hash in them.

## Apache

An example with the modules `ssl`, `headers`, `brotli` and `deflate`:

```
<VirtualHost *:443>
    ServerName window.example.org
    DocumentRoot /var/www/paxon-window
    SSLEngine on
    SSLCertificateFile /path/to/fullchain.pem
    SSLCertificateKeyFile /path/to/privkey.pem

    <Directory /var/www/paxon-window>
        Require all granted
        Options None
        AllowOverride None
        DirectoryIndex index.html
    </Directory>

    AddType application/wasm .wasm
    AddOutputFilterByType BROTLI_COMPRESS;DEFLATE text/html text/css text/javascript application/javascript application/wasm

    # Apache changes the ETag of what it compresses and then never answers 304: the time of the
    # file does instead
    FileETag None

    Header always set Content-Security-Policy "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data:; connect-src 'self' ws: wss:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
    Header always set Referrer-Policy "no-referrer"
    Header always set X-Content-Type-Options "nosniff"
    Header always set Cache-Control "no-cache"
</VirtualHost>
```

`AddOutputFilterByType BROTLI_COMPRESS;DEFLATE` takes Brotli where the browser knows it, else gzip.

`https://desktop.paxon.app` is set up like this; its files are in `/srv/paxon-window`.

# The web version on a server

It is a folder of five plain files. The server only hands them out: there is no program to run, no
database and no accounts. The cabins people design stay in their own browsers.

## Get the files

Either copy them from a computer that has built them, or build them on any computer:

```sh
rustup target add wasm32-unknown-unknown
cargo install cargo-about --locked --version 0.9.3 --features cli
# The version must be the one of wasm-bindgen in Cargo.lock.
cargo install wasm-bindgen-cli --locked --version 0.2.131
# wasm-opt comes with binaryen: https://github.com/WebAssembly/binaryen/releases
scripts/web.sh          # writes dist/web
```

The build is heavy (Bevy), so on a small server copy the finished files instead.

## Serve them

Any web server will do, at the root of a site or in a folder of one. What matters:

- **Compression.** `cabindesign_bg.wasm` is 30 MB, and 9 MB with gzip. Many servers do not compress
  `application/wasm` unless told to. Compressing it once beforehand spares the server.
- **Caching.** `index.html` must be checked on every visit (`Cache-Control: no-cache`). It asks for
  the others with their version in the address, so those can be kept for long.
- **One address.** Browsers keep the saved cabins by address (scheme, host and port). If it changes,
  people no longer see their cabins, so choose the final one, with HTTPS, before telling others.
- **Licence.** Keep `LICENSE` and `THIRD-PARTY-LICENSES.txt` with the rest. The page links to the
  source; if you change the program, link to your own source.

For nginx, as a start (not tried yet), with the files in `/var/www/cabindesign`:

```sh
gzip -9 -k /var/www/cabindesign/cabindesign_bg.wasm /var/www/cabindesign/cabindesign.js
```

```nginx
location /cabindesign/ {
    root /var/www;
    gzip_static on;    # needs the module of the same name, which most packages have
    add_header Cache-Control "no-cache";

    location ~ \.(wasm|js)$ {
        add_header Cache-Control "public, max-age=31536000, immutable";
    }
}
```

After an update, make the `.gz` files again, or the server goes on giving out the old program.

## Check it

```sh
curl -sI -H 'Accept-Encoding: gzip' https://EXAMPLE/cabindesign/cabindesign_bg.wasm
```

It should say `200`, `Content-Encoding: gzip` and a length of about 9 MB. Then open the page, add a
chair and reload: the chair should still be there.

`cabin http`, the API for AIs, is not part of this. It is made for one's own computer only and must
not be put on the internet.

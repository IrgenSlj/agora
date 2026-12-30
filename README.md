# The city

A playable draft: Agora's four repositories as one city, drawn with characters. Buildings are files, people are
functions, trees are tests. Open `index.html` through any web server, or see it on Agora's site under `/game/`.

- `visit.wasm`: the game, our own Rust with no libraries.
- `world.txt`: the city, made from the public code of the four repositories.
- `index.html`: the page, with no libraries and no fonts; the letters are the game's own.
- `chip.js` and the `.glsl` files: the city drawn sharply by the graphics chip. A browser without WebGL 2 gets the plain drawing.
- `calm.m4a`, `fight.m4a`: the two pieces of music, made with our own studio program.

This branch holds only the built page; the site copies it. The same licences as Agora: MIT or Apache 2.0.

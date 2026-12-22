# The cube viewer

`agora draw --cube` draws every crate as a block. Each floor is a layer, from 0 at the bottom
to 7 at the top. Each strip is a repository or a role. This is the viewer's contract. Each rule
names the test that holds it. [Architecture, Views](architecture.md#views) sets the principles,
and [presentations](presentations.md) sets the audiences.

## The page

- Rust places and names everything (`agora-layout`: `cube.rs`, `cube_view.rs`). The page holds
  one picture per size, grouping and view. The script only shows, hides and zooms them
  (`the_cube_holds_a_picture_for_each_size_grouping_and_view`).
- A block's footprint follows its size: items (types, functions, constants, traits) or source
  lines. Its height follows its number of files. Its lid and sides are cut into its files.
- A strip's name shows from the zoom where it clears the others: first the two ends, then
  those between. The legend names every strip by its colour
  (`strip_names_never_meet_and_a_crowded_edge_keeps_its_ends`).
- A crate with no layer is listed under the cube, not placed
  (`the_cube_draws_every_crate_on_a_floor_and_lists_the_rest`). A graph with no floors gives a
  page that says so.
- Without the script, the page shows the iso view and a text list. The list says what each
  crate is for, floor by floor, from the top down. The controls stay hidden
  (`the_cube_controls_stay_hidden_without_the_script`).
- The page makes no request (`the_cube_makes_no_external_request`). The same graph gives the
  same bytes (`the_same_graph_gives_the_same_cube`).
- The page holds two scripts: the theme script that every page shares, and the cube's own
  `cube.js`.

## One view spec, three spellings

A view is a list of `key=value` words. `agora draft view SPEC` answers it as text, and its
`draw:` line names the command that draws it. `agora draw --cube --view SPEC` draws it, and
the page address carries it.

| Word | Values | Does |
|---|---|---|
| `floors` | `A` or `A-B`, 0 to 7 | Keeps those floors and sets the floor slider |
| `repos` | names, comma-separated | Keeps those repositories |
| `focus`, `around` | a crate; a number of steps | Keeps a crate and its neighbours (text and `--view` only) |
| `colour` | `repo`, `reach`, `role`, `balance`, `mix` | Colours the blocks |
| `group` | `repo`, `role` | Sets what a strip is |
| `size` | `items`, `lines` | Sets the footprint |
| `names` | `lid`, `callouts`, `off` | Puts names on the lids, in columns beside the cube, or nowhere |
| `view` | `iso`, `front`, `side`, `top` | Sets where the eye stands |
| `tokens` | a number | Caps the text answer; a page refuses it |

- `--view` keeps every crate in place and ghosts the crates it did not pick: they are faint,
  and their uses are hidden (`cube_view_ghosts_the_rest_and_picks_from_what_the_page_shows`).
- `--view` without `--cube`, `tokens=` on a page and an unknown word all exit 2. So do
  `size=`, `colour=balance` and `colour=mix` with `--public`.

## The address

- `#floors=2-5&repos=a,b&colour=reach&view=front`. The script reads the address once, on
  load. With no address, it uses the view the page was drawn with.
- It takes only the words a button or slider can show and ignores the rest. `repos=` counts
  only when the strips are repositories and the names sit side by side. A role cut stays out
  of the address.
- Each change writes the view back in the spec's words, so a link shares it and pastes into
  `--view` (`the_view_words_set_the_classes_and_the_address_the_script_reads`). Reading the
  address never starts a request.

## Controls

- Mode buttons for colour, size, grouping, view and names
  (`the_cube_starts_with_the_buttons_of_its_classes_pressed`). Changing the grouping makes
  the strip cut whole again.
- A floor slider on the left and a strip slider on top. Ghost shows the cut-away crates faint
  instead of hiding them. Fit and Reset.
- Hover a block to see its card and its uses. Click pins the card, and Esc lets it go.
- The mouse moves the cube at once. A finger scrolls the page past it until a tap takes the
  cube: then one finger moves it, two zoom, a double tap fits, a tap pins a card, and
  **Let go to scroll** gives the page back
  (`a_finger_scrolls_past_the_cube_until_a_tap_takes_it`).
- Keys: `+` or `=` zooms in, `-` zooms out, `0` fits, and the arrows move the picture.

## Colours

The colours come from `agora-model/theme.json`, in both modes. A use takes its user's
repository colour, and a neutral colour in the other modes.

- `repo`: each repository's colour. `role`: each role's colour.
- `reach`: a ramp up to the crate the most crates depend on, directly or not.
- `balance`: how far a crate sits from the line where abstract and stable balance. The ramp
  is full at 0.8.
- `mix`: a block's cells coloured by item kind (types, functions, constants, traits).

## The public cube

`--public --cube` holds catalogue crates only, with blocks of one size. It has no size
control and no `balance` or `mix` mode, because those need counts and item kinds. It carries
no counts or details (`public_cube_holds_catalogue_crates_only`,
`the_public_cube_holds_no_counts_or_details`, `the_public_cube_offers_only_the_modes_it_holds`,
`the_public_cube_colours_only_by_what_it_holds`).

## On the deploy

The preview opens on the bar from `agora draw --tabs`, and the cube sits in its own frame.
The bar's Bright/Dark button sets the mode of every page. A page opened alone follows
`?theme=`, or else the device.

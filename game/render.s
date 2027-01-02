; SPDX-License-Identifier: Apache-2.0
;
; Draws the light of the torch: the only part of the screen that changes in
; most frames.
;
; 1. When nothing that shows in the light has changed, nothing is drawn.
; 2. A cache holds a pointer to the picture of each tile under the light.
; 3. The tile pictures go straight to the screen, row by row, for the span
;    of the light in that row: POP walks the cache, two OUTD write a tile
;    row, and OUTD decrements B, the column, as it goes. The outer rings
;    of the light take dimmer sets of the pictures, made once: the dim
;    ring keeps the odd levels (AND 55h), the outer ring half of those
;    pixels (AND 11h and 44h on alternate world rows).
; 4. What was lit in the last frame and is not lit now is written black,
;    in the same pass where it can be.
; 5. Right after a row with a sprite, the sprite goes over it (sprites.s).
;
; The spans of the light are kept for each screen row in two pairs of
; pages, first and last columns: one pair for this frame and one for the
; last. The pairs swap after each frame drawn.

	.module render
	.hd64
	.include "world.inc"

	.globl	_torch_table
	.globl	tile_at
	.globl	theme_at
	.globl	tile_row_fetch
	.globl	mods_gen
	.globl	_tile_flags
	.globl	gfx_base
	.globl	cam_bx
	.globl	cam_y
	.globl	torch_level
	.globl	hero_x
	.globl	hero_y
	.globl	hero_sprite

	.globl	render_init
	.globl	render_window
	.globl	span_clear
	.globl	make_dim_pages
	.globl	redraw
	.globl	win_cc
	.globl	win_cr
	.globl	win_ry
	.globl	win_top
	.globl	spr_row
	.globl	spr_rows_hi
	.globl	cur_hi
	.globl	draw_sprites_hook
	.globl	out_span
	.globl	erase_span
	.globl	is_solid
	.globl	black_span
	.globl	flash_on
	.globl	flash_span
	.globl	times64
	.globl	index_a

PLAY_ROWS = 232			; rows above the status line
RUN_BYTES = 64			; OUTD in the run
MAX_ROWS = 127			; rows of the largest light, and more
KIN_ABOVE = 0x88		; in the page of the run: kinds of the row above
KIN_ROW = 0xc8			; and of the row (KIN_ABOVE with bit 6 set)
CACHE_COLS = 32			; tile pointers in a row of the cache
CACHE_ROWS = 16
CACHE_USED = 28			; columns filled
DIM_PAGE = 8			; the dim pictures: 8 pages above the full ones
OUTER_PAGE = 16			; the outer ring pictures
KEY_BYTES = 11

	.area	_DATA
win_cc:		.ds	1		; screen column (byte) of the middle of the light
win_cr:		.ds	1		; screen row of the middle
win_ry:		.ds	1		; rows from the middle to the edge
win_top:	.ds	2		; screen row of buffer row 0 (may be negative)
shape_level:	.ds	1		; the torch size of shape_tab
cache_tx0:	.ds	2		; tile column of cache column 0
cache_ty0:	.ds	2		; tile row of cache row 0
cache_rows:	.ds	1
save_sp:	.ds	2
fk_r0:		.ds	1		; fill_block: the first row
fk_nr:		.ds	1		; rows
fk_c0:		.ds	1		; the first tile
fk_nc:		.ds	1		; tiles
fk_tx:		.ds	2		; the tile column of fk_c0
kin_hi:		.ds	1		; the page of the kinds rows
fb_cache:	.ds	2		; the cache row of the row, less 64
fb_src:		.ds	2
fb_shape:	.ds	2		; the shape of the row
fb_s:		.ds	1		; the screen row
fb_n:		.ds	1		; rows left
fb_fy2:		.ds	1		; 2 * the row in the tile pictures
fb_r0:		.ds	1		; the first buffer row on the screen
fb_m:		.ds	1		; the middle of the light, as the tiles count
shape_wide:	.ds	1		; the largest outer half width less one
seg_tmp:	.ds	9		; the runs of a row worked out in the row
sg_first:	.ds	1
sg_last:	.ds	1
fd_last:	.ds	1		; the last column of the span
fd_first:	.ds	1
fd_left:	.ds	1		; black bytes on the left of the span
cur_hi:		.ds	1		; the page of the first columns of this frame
prev_hi:	.ds	1		; and of the last frame
cur_top:	.ds	1		; the rows lit in this frame
cur_bot:	.ds	1
cur_n:		.ds	1		; their number, 0 when none
prev_top:	.ds	1		; the rows lit in the last frame
prev_bot:	.ds	1
still:		.ds	1		; set when the light did not move on the screen
last_cc:	.ds	1		; where it was in the last frame drawn
last_cr:	.ds	1
last_ok:	.ds	1		; and set when that frame had no picture
redraw:		.ds	1		; set to draw the light in the next frame
key:		.ds	KEY_BYTES	; what the last frame drawn was made of
zeros:		.ds	RUN_BYTES	; black, for erasing
draw_sprites_hook: .ds	2	; makes the sprites ready before the light is drawn
key_tx0:	.ds	2		; the cache was made for these
key_ty0:	.ds	2
key_rows:	.ds	1
key_gen:	.ds	1

	.area	_BUFFERS
cache:		.ds	CACHE_COLS * CACHE_ROWS * 2
; For each buffer row: the half widths of the light less one (-1 when
; none): outer edge, end of the dim ring, end of the full light.
shape_tab:	.ds	3 * MAX_ROWS
seg88:		.ds	9 * MAX_ROWS
seg89:		.ds	9 * MAX_ROWS
; Seven pages: two pairs of span pages; the run of OUTD, with the kinds
; rows of fill_block in it; pic_lo and pic_hi.
pages:		.ds	256 + 7 * 256

	.area	_CODE

; Forgets what was lit: used after the screen was cleared.
span_clear:
	ld	a,#255
	ld	(prev_top),a
	xor	a
	ld	(prev_bot),a
	ld	(last_ok),a
	inc	a
	ld	(redraw),a
	ret

render_init:
	ld	hl,#pages + 255
	ld	l,#0
	ld	a,h
	ld	(cur_hi),a
	add	a,#2
	ld	(prev_hi),a
	add	a,#2
	ld	(os_jp + 2),a
	ld	(kin_hi),a
	push	af
	inc	a
	ld	(fc_lo + 1),a
	call	make_pic_tabs
	pop	af
	; The run: 64 OUTD and a RET, which ends at byte 80h of its page.
	ld	h,a
	ld	l,#0
	ld	b,#RUN_BYTES
1$:	ld	(hl),#0xed
	inc	hl
	ld	(hl),#0xab
	inc	hl
	djnz	1$
	ld	(hl),#0xc9
	ld	a,#255
	ld	(shape_level),a
	call	span_clear
	ld	hl,#no_sprites
	ld	(draw_sprites_hook),hl
no_sprites:
	ret

; Makes the dim and the outer ring sets of the tile pictures from the full
; ones. Again after the full ones change.
make_dim_pages:
	ld	hl,(gfx_base)
	ld	bc,#4 * 512
1$:	ld	e,(hl)
	ld	a,h
	add	a,#DIM_PAGE
	ld	h,a
	ld	a,e
	and	#0x55
	ld	(hl),a
	ld	a,h
	add	a,#OUTER_PAGE - DIM_PAGE
	ld	h,a
	; The row in the picture is bits 1-3 of the address: 11h on even rows.
	ld	a,#0x11
	bit	1,l
	jr	z,2$
	ld	a,#0x44
2$:	and	e
	ld	(hl),a
	ld	a,h
	sub	#OUTER_PAGE
	ld	h,a
	inc	hl
	dec	bc
	ld	a,b
	or	c
	jr	nz,1$
	ld	a,#1
	ld	(redraw),a
	ret

; HL = 64 * A.
times64:
	ld	l,a
	ld	h,#0
	add	hl,hl
	add	hl,hl
	add	hl,hl
	add	hl,hl
	add	hl,hl
	add	hl,hl
	ret

; HL = address of byte A in table HL. Keeps DE, BC.
index_a:
	add	a,l
	ld	l,a
	ret	nc
	inc	h
	ret

; Draws the light. Before the call: win_cc, win_cr (the middle of the light
; on the screen), torch_level, cam_bx and cam_y.
render_window:
	ld	a,(torch_level)
	ld	hl,#shape_level
	cp	(hl)
	call	nz,make_shape
	ld	a,(win_cr)
	ld	l,a
	ld	h,#0
	ld	a,(win_ry)
	ld	e,a
	ld	d,#0
	or	a
	sbc	hl,de
	ld	(win_top),hl		; win_cr - ry
	call	changed
	ret	z
	ld	hl,(draw_sprites_hook)
	call	call_hl			; the sprites, ready for spr_row
	call	fill_cache
	call	place_same
	call	fill_buffer
	ld	a,(still)
	or	a
	call	z,erase_old
	; The spans of this frame become the old ones.
	ld	a,(cur_hi)
	ld	b,a
	ld	a,(prev_hi)
	ld	(cur_hi),a
	ld	a,b
	ld	(prev_hi),a
	ld	a,(cur_top)
	ld	(prev_top),a
	ld	a,(cur_bot)
	ld	(prev_bot),a
	ret

call_hl:
	jp	(hl)

; Sets still when the light is where it was on the screen, as it is when
; the camera goes along with the hero. Its spans are the old ones then, so
; nothing beside it is to be erased. Not after a lightning picture.
place_same:
	ld	hl,#last_cc
	ld	b,#1
	ld	a,(win_cc)
	cp	(hl)
	jr	z,1$
	ld	b,#0
	ld	(hl),a
1$:	inc	hl
	ld	a,(win_cr)
	cp	(hl)
	jr	z,2$
	ld	b,#0
	ld	(hl),a
2$:	inc	hl
	ld	a,(hl)
	and	b
	ld	b,a
	ld	a,(flash_on)
	or	a
	ld	(hl),#1
	jr	z,3$
	ld	(hl),#0
	ld	b,#0
3$:	ld	a,b
	ld	(still),a
	or	a
	ret	z
	; The old spans are those of this frame.
	ld	a,(cur_hi)
	ld	b,a
	ld	a,(prev_hi)
	ld	(cur_hi),a
	ld	a,b
	ld	(prev_hi),a
	ret

; NZ when anything drawn in the light differs from the last frame drawn,
; or redraw was set.
changed:
	ld	a,(redraw)
	ld	c,a
	xor	a
	ld	(redraw),a
	ld	hl,#key
	ld	a,(win_cc)
	call	key_byte
	ld	a,(win_cr)
	call	key_byte
	ld	a,(cam_bx)
	call	key_byte
	ld	a,(cam_bx + 1)
	call	key_byte
	ld	a,(cam_y)
	call	key_byte
	ld	a,(cam_y + 1)
	call	key_byte
	ld	a,(torch_level)
	call	key_byte
	ld	a,(mods_gen)
	call	key_byte
	ld	a,(hero_x)
	call	key_byte
	ld	a,(hero_y)
	call	key_byte
	ld	a,(hero_sprite)
	call	key_byte
	ld	a,c
	or	a
	ret

key_byte:
	cp	(hl)
	jr	z,1$
	ld	(hl),a
	ld	c,#1
1$:	inc	hl
	ret

; The shape of the light of torch size A, a row for each buffer row, and
; win_ry. The width table starts at the middle row.
make_shape:
	ld	(shape_level),a
	ld	hl,#last_ok
	ld	(hl),#0
	add	a,a
	ld	hl,#_torch_table
	call	index_a
	ld	a,(hl)
	inc	hl
	ld	h,(hl)
	ld	l,a
	ld	a,(hl)			; rows from the middle, the middle included
	dec	a
	ld	(win_ry),a
	inc	hl			; the middle row
	ld	c,a
	ld	de,#shape_tab
	push	hl
	or	a
	jr	z,2$
	; The top half: rows ry .. 1 of the table.
	ld	b,#0
	add	hl,bc
	add	hl,bc
	add	hl,bc
	ld	b,c
1$:	call	ms_entry
	push	bc
	ld	bc,#-6
	add	hl,bc
	pop	bc
	djnz	1$
2$:	pop	hl
	; The bottom half: rows 0 .. ry.
	ld	b,c
	inc	b
3$:	call	ms_entry
	djnz	3$
	ld	hl,(win_ry)
	ld	h,#0
	ld	d,h
	ld	e,l
	add	hl,hl
	add	hl,de
	ld	de,#shape_tab
	add	hl,de
	ld	a,(hl)			; the outer width of the middle row
	ld	(shape_wide),a
	call	make_segs
	ld	a,#1
	ld	(redraw),a
	ret

; Copies the three widths at HL, less one, to DE. Keeps BC.
ms_entry:
	ld	a,(hl)
	dec	a
	ld	(de),a
	inc	hl
	inc	de
	ld	a,(hl)
	dec	a
	ld	(de),a
	inc	hl
	inc	de
	ld	a,(hl)
	dec	a
	ld	(de),a
	inc	hl
	inc	de
	ret

; Z clear (NZ) when tile kind A is solid. Keeps BC, DE, HL.
is_solid:
	cp	#T_WALL
	jr	z,yes_solid
	cp	#T_ROCK
	jr	z,yes_solid
	cp	#T_BREAK
	jr	z,yes_solid
	cp	#T_CRUMBLE
	jr	z,yes_solid
	cp	#T_GRASS
	jr	z,yes_solid
	cp	#T_GATE
	jr	z,yes_solid
	cp	#T_ALTAR
	jr	z,yes_solid
	cp	a			; Z: not solid
	ret
yes_solid:
	or	#1			; NZ
	ret

; Fills the cache with the picture pointers of the tiles under the light.
; The cache is kept while its corner and the tiles stay the same.
fill_cache:
	; Tile rows: from (cam_y + win_top) >> 3, enough for 2 ry + 1 rows.
	ld	hl,(win_top)
	ld	de,(cam_y)
	add	hl,de
	bit	7,h
	jp	z,1$
	ld	hl,#0
1$:	srl	h
	rr	l
	srl	h
	rr	l
	srl	h
	rr	l
	res	0,l			; on 2 rows
	ld	(cache_ty0),hl
	ld	a,(win_ry)
	add	a,a
	add	a,#24
	srl	a
	srl	a
	srl	a
	cp	#CACHE_ROWS
	jr	c,2$
	ld	a,#CACHE_ROWS
2$:	ld	(cache_rows),a
	; Tile columns: from (cam_bx + win_cc - 24) >> 1.
	ld	a,(win_cc)
	ld	l,a
	ld	h,#0
	ld	de,(cam_bx)
	add	hl,de
	ld	de,#24
	or	a
	sbc	hl,de
	jr	nc,3$
	ld	hl,#0
3$:	srl	h
	rr	l
	ld	a,l
	and	#0xfc			; on 4 tiles: fewer new caches
	ld	l,a
	ld	(cache_tx0),hl
	; What changed since the cache was made? The light moves on by 4
	; tiles across or 2 rows down at a time: the pointers move over, and
	; only the new tiles are worked out.
	ld	a,(cache_rows)
	ld	hl,#key_rows
	cp	(hl)
	jp	nz,fc_full
	ld	a,(mods_gen)
	ld	hl,#key_gen
	cp	(hl)
	jp	nz,fc_full
	ld	hl,(cache_tx0)
	ld	de,(key_tx0)
	or	a
	sbc	hl,de
	ex	de,hl			; DE = across
	ld	hl,(cache_ty0)
	ld	bc,(key_ty0)
	or	a
	sbc	hl,bc			; HL = down
	ld	a,h
	or	l
	jr	nz,fc_vert
	ld	a,d
	or	e
	ret	z			; the same tiles
	ld	a,e
	cp	#4
	jr	nz,11$
	ld	a,d
	or	a
	jp	z,fc_right
11$:	ld	a,e
	cp	#-4
	jp	nz,fc_full
	ld	a,d
	inc	a
	jp	z,fc_left
	jp	fc_full
fc_vert:
	ld	a,d
	or	e
	jp	nz,fc_full
	ld	a,(cache_rows)
	cp	#3
	jp	c,fc_full
	ld	a,l
	cp	#2
	jr	nz,2$
	ld	a,h
	or	a
	jp	z,fc_down
2$:	ld	a,l
	cp	#-2
	jp	nz,fc_full
	ld	a,h
	inc	a
	jp	z,fc_up
	; fall through

; All of the cache.
fc_full:
	call	fc_keys
	xor	a
	ld	(fk_r0),a
	ld	(fk_c0),a
	ld	a,(cache_rows)
	ld	(fk_nr),a
	ld	a,#CACHE_USED
	ld	(fk_nc),a
	jp	fill_block

; The light went 4 tiles right: each row's pointers move 4 slots up (the
; rows run from the right), and the 4 new tiles go into slots 0 .. 3.
fc_right:
	call	fc_keys
	ld	hl,#cache + 2 * CACHE_USED - 8 - 1
	ld	de,#cache + 2 * CACHE_USED - 1
	ld	a,(cache_rows)
1$:	push	hl
	push	de
	ld	bc,#2 * CACHE_USED - 8
	lddr
	pop	de
	pop	hl
	ld	bc,#CACHE_COLS * 2
	add	hl,bc
	ex	de,hl
	add	hl,bc
	ex	de,hl
	dec	a
	jr	nz,1$
	ld	a,#CACHE_USED - 4
	jr	fc_cols

; The light went 4 tiles left: 4 slots down, the new tiles at the top.
fc_left:
	call	fc_keys
	ld	hl,#cache + 8
	ld	de,#cache
	ld	a,(cache_rows)
1$:	push	hl
	push	de
	ld	bc,#2 * CACHE_USED - 8
	ldir
	pop	de
	pop	hl
	ld	bc,#CACHE_COLS * 2
	add	hl,bc
	ex	de,hl
	add	hl,bc
	ex	de,hl
	dec	a
	jr	nz,1$
	xor	a
fc_cols:
	ld	(fk_c0),a
	ld	a,#4
	ld	(fk_nc),a
	xor	a
	ld	(fk_r0),a
	ld	a,(cache_rows)
	ld	(fk_nr),a
	jp	fill_block

; The light went 2 rows down: the rows move up, 2 new rows at the bottom.
fc_down:
	call	fc_keys
	call	fc_moved_bytes
	ld	hl,#cache + 2 * CACHE_COLS * 2
	ld	de,#cache
	ldir
	ld	a,(cache_rows)
	sub	#2
	jr	fc_rows

; The light went 2 rows up: the rows move down, 2 new rows at the top.
fc_up:
	call	fc_keys
	call	fc_moved_bytes
	push	bc
	ld	a,(cache_rows)
	sub	#2
	call	times64
	ld	de,#cache - 1
	add	hl,de			; the last byte of the rows kept
	ld	de,#2 * CACHE_COLS * 2
	push	hl
	add	hl,de
	ex	de,hl
	pop	hl
	pop	bc
	lddr
	xor	a
fc_rows:
	ld	(fk_r0),a
	xor	a
	ld	(fk_c0),a
	ld	a,#2
	ld	(fk_nr),a
	ld	a,#CACHE_USED
	ld	(fk_nc),a
	jp	fill_block

; BC = the bytes of the rows kept when the cache moves by 2 rows.
fc_moved_bytes:
	ld	a,(cache_rows)
	sub	#2
	call	times64
	ld	b,h
	ld	c,l
	ret

; The cache is made for the tiles it is being made for now.
fc_keys:
	ld	hl,(cache_tx0)
	ld	(key_tx0),hl
	ld	hl,(cache_ty0)
	ld	(key_ty0),hl
	ld	a,(cache_rows)
	ld	(key_rows),a
	ld	a,(mods_gen)
	ld	(key_gen),a
	ret

; Works out the pointers of fk_nr cache rows from fk_r0, for fk_nc tiles
; from tile fk_c0 of each. A pointer is gfx_base + theme * 512 + picture *
; 16; the picture is the kind, or the kind + 16 for a solid tile under one
; that is not (the edge on top of floors), from pic_lo and pic_hi.
fill_block:
	ld	hl,(cache_tx0)
	ld	a,(fk_c0)
	call	index_a
	ld	(fk_tx),hl
	; The kinds of the row above the first.
	ld	hl,(cache_ty0)
	ld	a,(fk_r0)
	call	index_a
	dec	hl
	ex	de,hl
	ld	a,(kin_hi)
	ld	h,a
	ld	l,#KIN_ABOVE
	push	hl
	pop	ix
	ld	a,(fk_nc)
	ld	b,a
	ld	hl,(fk_tx)
	call	tile_row_fetch		; keeps DE
	inc	de
	; IY = the slot of tile fk_c0 in row fk_r0.
	ld	a,(fk_r0)
	call	times64
	ld	bc,#cache
	add	hl,bc
	ld	a,(fk_c0)
	neg
	add	a,#CACHE_USED - 1
	add	a,a
	call	index_a
	push	hl
	pop	iy
	ld	a,(fk_nr)
fk_row:
	push	af
	push	de
	ld	hl,(cache_tx0)
	call	theme_at		; one theme for the row is enough
	add	a,a			; theme * 512: * 2 in the high byte
	ld	c,a
	ld	a,(gfx_base + 1)
	add	a,c
	ld	(fc_hi + 1),a
	ld	a,(kin_hi)
	ld	h,a
	ld	l,#KIN_ROW
	push	hl
	pop	ix
	ld	a,(fk_nc)
	ld	b,a
	ld	hl,(fk_tx)
	call	tile_row_fetch
	push	iy
	ld	a,(kin_hi)
	ld	h,a
	ld	l,#KIN_ABOVE
	ld	a,(fk_nc)
	ld	b,a
fc_col:
	set	6,l
	ld	a,(hl)			; the kind
	res	6,l
	ld	c,(hl)			; the kind above
	ld	(hl),a			; the kind above in the next row
	add	a,a
	add	a,a
	add	a,a
	add	a,a
	or	c
	ld	e,a
fc_lo:	ld	d,#0			; the page of pic_lo
	ld	a,(de)
	ld	0(iy),a
	inc	d
	ld	a,(de)
fc_hi:	add	a,#0			; the pages of the theme
	ld	1(iy),a
	dec	iy
	dec	iy
	inc	l
	djnz	fc_col
	pop	iy
	ld	bc,#CACHE_COLS * 2
	add	iy,bc
	pop	de
	inc	de
	pop	af
	dec	a
	jr	nz,fk_row
	ret

; pic_lo and pic_hi, for each kind * 16 + the kind above: the low byte
; and the page of picture * 16. A solid kind under air, or other than wall
; under wall, is drawn with its top edge.
make_pic_tabs:
	ld	a,(fc_lo + 1)
	ld	h,a
	ld	l,#0
1$:	ld	a,l
	and	#0x0f
	call	kind_solid
	ld	c,a			; the kind above is solid: 1
	ld	a,l
	rrca
	rrca
	rrca
	rrca
	and	#0x0f
	ld	b,a			; the kind
	; A block of wall on rock keeps the rock's edge, so the floor under
	; a block does not look broken.
	ld	a,l
	and	#0x0f
	cp	#T_WALL
	jr	nz,3$
	ld	a,b
	cp	#T_WALL
	jr	z,3$
	ld	c,#0
3$:	ld	a,b
	call	kind_solid
	or	a
	jr	z,2$
	ld	a,c
	or	a
	jr	nz,2$
	ld	a,b
	add	a,#16			; an edge
	ld	b,a
2$:	ld	a,b
	add	a,a
	add	a,a
	add	a,a
	add	a,a
	ld	(hl),a			; (picture * 16) & FFh
	inc	h
	ld	a,b
	rrca
	rrca
	rrca
	rrca
	and	#0x0f
	ld	(hl),a			; picture / 16
	dec	h
	inc	l
	jr	nz,1$
	ret

; A = 1 when tile kind A is solid, else 0. Keeps BC, HL.
kind_solid:
	push	hl
	ld	hl,#_tile_flags
	call	index_a
	ld	a,(hl)
	and	#1			; TF_SOLID
	pop	hl
	ret

; Works out the span of the light in each screen row on the screen, and
; draws the tiles under it. Each row has five runs of tiles: outer ring,
; dim ring, full light, dim ring, outer ring. A tile takes the ring of its
; brightest byte. A row goes straight from the tile pictures to the screen,
; from the right, two OUTD a tile; right after a row with a sprite, the
; sprite goes over it (spr_row). The constants of the frame are patched
; into the code.
;
; Tiles are counted from (screen column + bx0 + 64) / 2, where bx0 =
; cam_bx - 2 * cache_tx0: the 64 keeps the numbers positive. The middle
; of the light, m = win_cc + bx0 + 64, is 88 .. 95 unless the cache meets
; the left edge of the world. For those the runs of each row are worked
; out once for each torch size (seg88, seg89); other frames, and frames
; where the light meets the side of the screen, work them out for each
; row. A row of runs (SEG bytes):
;   0  outer half width less one (negative: no light in the row)
;   1  the ring page of a half tile on the right (only its left byte is
;      lit), or -1
;   2  .. 6  whole tiles: outer, dim, full, dim, outer, from the right
;   7  the ring page of a half tile on the left (only its right byte), or -1
;   8  the cache byte of the right tile: the cache rows run from the right
SEG = 9
M_LOW = 88

fill_buffer:
	ld	a,#255
	ld	(cur_top),a
	xor	a
	ld	(cur_bot),a
	ld	(cur_n),a
	; The rows on the screen: max(win_top, 0) .. min(win_top + 2 ry, 231).
	ld	hl,(win_top)
	ld	a,(win_ry)
	add	a,a
	ld	e,a
	ld	d,#0
	add	hl,de
	bit	7,h
	ret	nz			; above the screen
	ld	a,h
	or	a
	jr	nz,1$
	ld	a,l
	cp	#PLAY_ROWS
	jr	c,2$
1$:	ld	a,#PLAY_ROWS - 1
2$:	ld	c,a			; the last row
	ld	hl,(win_top)
	bit	7,h
	jr	z,3$
	ld	hl,#0
3$:	ld	a,h
	or	a
	ret	nz			; below the screen
	ld	a,l
	cp	#PLAY_ROWS
	ret	nc
	ld	(cur_top),a
	ld	(fb_s),a
	ld	b,a
	ld	a,c
	ld	(cur_bot),a
	sub	b
	inc	a
	ld	(cur_n),a
	ld	(fb_n),a

	; The first buffer row: cur_top - win_top.
	ld	l,b
	ld	h,#0
	ld	de,(win_top)
	or	a
	sbc	hl,de
	ld	a,l
	ld	(fb_r0),a
	push	af
	ld	l,a
	ld	h,#0
	ld	e,l
	ld	d,h
	add	hl,hl
	add	hl,de
	ld	de,#shape_tab
	add	hl,de
	ld	(fb_shape),hl
	pop	af

	; Direct rows erase beside themselves, unless a lightning picture is up.
	ld	a,(prev_top)
	ld	(fd_ptop + 1),a
	ld	b,a
	ld	a,(prev_bot)
	sub	b
	inc	a
	jr	nc,5$
	xor	a			; nothing was lit
5$:	ld	(fd_pn + 1),a
	ld	a,(prev_hi)
	ld	(fd_phi + 1),a
	ld	a,(flash_on)
	or	a
	ld	a,#0			; jr +0: on to fd_old
	jr	z,6$
	ld	a,#fd_go - fd_old
6$:	ld	(fd_flash + 1),a
	; The rows with sprites: spr_row puts them over the light once drawn.
	ld	a,(spr_rows_hi)
	ld	(fb_spr + 1),a
	ld	(fr_spr + 1),a

	; The constants.
	ld	hl,(cache_tx0)
	add	hl,hl
	ex	de,hl
	ld	hl,(cam_bx)
	or	a
	sbc	hl,de
	ld	a,l
	add	a,#64			; bx0 + 64
	ld	(fb_bxa + 1),a
	ld	(fb_bxb + 1),a
	ld	b,a
	ld	a,(win_cc)
	ld	(fb_cca + 1),a
	ld	(fb_ccb + 1),a
	ld	(ff_cca + 1),a
	ld	(ff_ccb + 1),a
	add	a,b			; m
	ld	(fb_m),a
	call	patch_m
	ld	a,(cur_hi)
	ld	(fb_hi + 1),a
	ld	(ff_hi + 1),a

	; The world row of the first row, and its row in the cache.
	ld	a,(cur_top)
	ld	l,a
	ld	h,#0
	ld	de,(cam_y)
	add	hl,de
	ld	a,l
	and	#7
	add	a,a
	ld	(fb_fy2),a
	srl	h
	rr	l
	srl	h
	rr	l
	srl	h
	rr	l
	ld	de,(cache_ty0)
	or	a
	sbc	hl,de
	ld	a,l
	call	times64
	ld	de,#cache
	add	hl,de
	ld	(fb_cache),hl

	; The runs from a table, when m is 88 .. 95 and the light stays off
	; the sides of the screen. m + 2 k moves every tile k on and keeps the
	; runs: the table of m - 88 odd or even does, with the cache byte 2 k
	; lower.
	xor	a
	ld	(fb_shift + 1),a
	ld	a,(fb_m)
	sub	#M_LOW
	cp	#8
	jp	nc,fb_slow
	ld	hl,#seg88
	srl	a
	jr	nc,4$
	ld	hl,#seg89
4$:	add	a,a
	neg
	ld	(fb_shift + 1),a
	ld	a,(win_cc)
	ld	b,a
	ld	a,(shape_wide)
	ld	c,a
	ld	a,b
	sub	c
	jp	c,fb_slow
	ld	a,b
	add	a,c
	cp	#128
	jp	nc,fb_slow
	; IX = the table row of the first buffer row.
	push	hl
	ld	a,(fb_r0)
	ld	l,a
	ld	h,#0
	ld	e,l
	ld	d,h
	add	hl,hl
	add	hl,hl
	add	hl,hl
	add	hl,de			; * 9
	pop	de
	add	hl,de
	push	hl
	pop	ix
	ld	a,(flash_on)
	or	a
	jp	z,fr_start
	ld	a,#SEG
	ld	(fb_step + 1),a
	ld	hl,#ff_row
	ld	(fb_loop + 1),hl
	jp	ff_row
fb_slow:
	xor	a
	ld	(fb_shift + 1),a
	ld	ix,#seg_tmp
	ld	(fb_step + 1),a
	ld	hl,#fb_row
	ld	(fb_loop + 1),hl
	; fall through

; A row, the runs worked out here.
fb_row:
	ld	hl,(fb_shape)
	ld	a,(hl)			; outer
	inc	hl
	ld	b,(hl)			; dim
	inc	hl
	ld	c,(hl)			; full
	inc	hl
	ld	(fb_shape),hl
	ld	d,a
	or	a
	jp	m,fb_empty
	; The span: middle - outer .. middle + outer, on the screen.
fb_cca:	ld	a,#0
	sub	d
	jr	nc,1$
	xor	a
1$:	ld	e,a			; first column
fb_ccb:	ld	a,#0
	add	a,d
	cp	#128
	jr	c,2$
	ld	a,#127
2$:	ld	d,a			; last column
	ld	a,(fb_s)
	ld	l,a
fb_hi:	ld	h,#0
	ld	(hl),e
	inc	h
	ld	(hl),d
	push	de
fb_bxa:	ld	a,#0
	add	a,e
	ld	e,a
fb_bxb:	ld	a,#0
	add	a,d
	ld	d,a
	call	seg_entry
	pop	de
	jp	fb_draw

; A row, the runs from the table.
ff_row:
	ld	d,0(ix)
	bit	7,d
	jp	nz,fb_empty
ff_cca:	ld	a,#0
	sub	d
	ld	e,a			; first column
ff_ccb:	ld	a,#0
	add	a,d
	ld	d,a			; last column
	ld	a,(fb_s)
	ld	l,a
ff_hi:	ld	h,#0
	ld	(hl),e
	inc	h
	ld	(hl),d
	; fall through

; Draws the runs of IX. E, D = the first and last columns of the span.
fb_draw:
	ld	a,e
	ld	(fd_first),a
	ld	a,d
	ld	(fd_last),a
	ld	a,8(ix)
fb_shift:
	add	a,#0			; -2 k from a table
	ld	hl,(fb_cache)
	add	a,l
	ld	l,a
	jr	nc,1$
	inc	h
1$:	ld	(fb_src),hl
	; Straight to the screen: B the column, C the row, E the row in
	; the tile pictures of the right byte, D the tiles of a run. What
	; was lit in the last frame beside the span is written black in the
	; same pass, and marked done for erase_old; not while a lightning
	; picture is up, whose bytes erase_old puts back.
	ld	a,(fb_s)
	ld	c,a
	xor	a
	ld	(fd_left),a
	ld	d,a			; black bytes on the right
fd_flash:
	jr	fd_go			; jr fd_old when no picture is up
fd_old:
	ld	a,c
fd_ptop:
	sub	#0			; prev_top
fd_pn:	cp	#0			; the rows lit in the last frame
	jr	nc,fd_go
	ld	l,c
fd_phi:	ld	h,#0			; prev_hi
	ld	a,(hl)			; old first
	ld	(hl),#1			; done: empty
	inc	h
	ld	e,(hl)			; old last
	ld	(hl),#0
	cp	e
	jr	z,1$
	jr	nc,fd_go		; nothing was lit
1$:	ld	l,a
	ld	a,(fd_first)
	sub	l
	jr	c,2$
	ld	(fd_left),a		; old first .. first - 1
2$:	ld	a,(fd_last)
	ld	l,a
	ld	a,e
	sub	l
	jr	c,fd_go
	ld	d,a			; last + 1 .. old last
fd_go:
	ld	a,(fd_last)
	add	a,#0x81
	add	a,d
	ld	b,a
	ld	a,d
	or	a
	jr	z,3$
	xor	a
4$:	dec	b
	out	(c),a
	dec	d
	jr	nz,4$
3$:	ld	a,(fb_fy2)
	inc	a
	ld	e,a
	di
	ld	(save_sp),sp
	ld	sp,(fb_src)
	ld	a,1(ix)
	or	a
	jp	m,fd_5
	pop	hl			; a half tile: its left byte
	ld	a,l
	add	a,e
	dec	a
	ld	l,a
	ld	a,h
	add	a,1(ix)
	ld	h,a
	outd
fd_5:	ld	a,2(ix)
	or	a
	jr	z,fd_4
	ld	d,a
fdl_5:	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#OUTER_PAGE
	ld	h,a
	outd
	outd
	dec	d
	jr	nz,fdl_5
fd_4:	ld	a,3(ix)
	or	a
	jr	z,fd_3
	ld	d,a
fdl_4:	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#DIM_PAGE
	ld	h,a
	outd
	outd
	dec	d
	jr	nz,fdl_4
fd_3:	ld	a,4(ix)
	or	a
	jr	z,fd_2
	ld	d,a
fdl_3:	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	outd
	outd
	dec	d
	jr	nz,fdl_3
fd_2:	ld	a,5(ix)
	or	a
	jr	z,fd_1
	ld	d,a
fdl_2:	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#DIM_PAGE
	ld	h,a
	outd
	outd
	dec	d
	jr	nz,fdl_2
fd_1:	ld	a,6(ix)
	or	a
	jr	z,fd_0
	ld	d,a
fdl_1:	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#OUTER_PAGE
	ld	h,a
	outd
	outd
	dec	d
	jr	nz,fdl_1
fd_0:	ld	a,7(ix)
	or	a
	jp	m,fd_end
	pop	hl			; a half tile: its right byte
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,7(ix)
	ld	h,a
	outd
fd_end:	ld	sp,(save_sp)
	ei
	ld	a,(fd_left)
	or	a
	jr	z,6$
	ld	d,a
	xor	a
5$:	dec	b
	out	(c),a
	dec	d
	jr	nz,5$
6$:	ld	l,c
fb_spr:	ld	h,#0			; the page of the slots in each row
	ld	a,(hl)
	or	a
	call	nz,spr_row
	jp	fb_next

; The common rows: runs from a table, straight to the screen, no lightning
; picture up. The state of the row lives in the code: fr_s (the screen
; row), fr_fy (the row in the tile pictures of the right byte), fr_cache
; (the cache row) and fr_n (rows left).
fr_start:
	ld	a,(win_cc)
	ld	(fr_cc + 1),a
	ld	a,(cur_hi)
	ld	(fr_chi + 1),a
	ld	a,(fd_ptop + 1)
	ld	(fr_ptop + 1),a
	ld	a,(fd_pn + 1)
	ld	(fr_pn + 1),a
	ld	a,(fd_phi + 1)
	ld	(fr_phi + 1),a
	ld	a,(fb_shift + 1)
	ld	(fr_shift + 1),a
	ld	a,(fb_s)
	ld	(fr_s + 1),a
	ld	a,(fb_fy2)
	inc	a
	ld	(fr_fy + 1),a
	ld	hl,(fb_cache)
	ld	(fr_cache + 1),hl
	ld	a,(fb_n)
	ld	(fr_n + 1),a
	ld	hl,#fr_row
	ld	a,(still)
	or	a
	jr	z,1$
	xor	a
	ld	(fr_lz + 1),a		; nothing to erase
	ld	a,(win_cc)
	add	a,#0x81
	ld	(fr_fcc + 1),a
	ld	hl,#fr_same
1$:	ld	(fr_loop + 1),hl
	jp	(hl)

; A row of a light that did not move: no span to work out or to erase.
fr_same:
	ld	a,(fr_s + 1)
	ld	c,a
	ld	a,0(ix)
	or	a
	jp	m,fr_next
fr_fcc:	add	a,#0			; win_cc + 81h
	ld	b,a
	jp	fr_right
fr_row:
	ld	d,0(ix)			; outer half width less one
	bit	7,d
	jp	nz,fr_empty
fr_cc:	ld	a,#0			; win_cc
	sub	d
	ld	e,a			; first column
	add	a,d
	add	a,d
	ld	d,a			; last column
fr_s:	ld	l,#0			; the screen row
fr_chi:	ld	h,#0			; cur_hi
	ld	(hl),e
	inc	h
	ld	(hl),d
	ld	c,l
	; What was lit in the last frame: black on the left (fr_lz) and on
	; the right (B) of the span, and the row marked done for erase_old.
	xor	a
	ld	(fr_lz + 1),a
	ld	b,a
	ld	a,l
fr_ptop:
	sub	#0			; prev_top
fr_pn:	cp	#0			; rows lit in the last frame
	jr	nc,fr_go
fr_phi:	ld	h,#0			; prev_hi
	ld	a,(hl)			; old first
	ld	(hl),#1
	inc	h
	ld	b,(hl)			; old last
	ld	(hl),#0
	cp	b
	jr	z,1$
	jr	nc,fr_none		; nothing was lit
1$:	ld	h,a
	ld	a,e
	sub	h
	jr	c,2$
	ld	(fr_lz + 1),a		; old first .. first - 1
2$:	ld	a,b
	sub	d
	ld	b,a			; last + 1 .. old last
	jr	nc,fr_go
fr_none:
	ld	b,#0
fr_go:
	ld	h,b
	ld	a,d
	add	a,#0x81
	add	a,b
	ld	b,a			; B = 80h + the rightmost column + 1
	ld	a,h
	or	a
	jr	z,4$
	xor	a
3$:	dec	b
	out	(c),a
	dec	h
	jr	nz,3$
4$:
fr_right:				; the cache byte of the right tile
	ld	a,8(ix)
fr_shift:
	add	a,#0
fr_cache:
	ld	hl,#0
	add	a,l
	ld	l,a
	jr	nc,5$
	inc	h
5$:
fr_fy:	ld	e,#0			; the row in the pictures, right byte
	di
	ld	(save_sp),sp
	ld	sp,hl
	ld	a,1(ix)
	or	a
	jp	m,fr_r5
	pop	hl			; a half tile: its left byte
	ld	a,l
	add	a,e
	dec	a
	ld	l,a
	ld	a,h
	add	a,1(ix)
	ld	h,a
	outd
fr_r5:	ld	a,2(ix)
	srl	a			; two tiles a turn
	jr	nc,16$
	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#OUTER_PAGE
	ld	h,a
	outd
	outd
	ld	a,2(ix)
	srl	a
16$:	jr	z,fr_r4
	ld	d,a
6$:
	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#OUTER_PAGE
	ld	h,a
	outd
	outd
	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#OUTER_PAGE
	ld	h,a
	outd
	outd
	dec	d
	jr	nz,6$
fr_r4:	ld	a,3(ix)
	srl	a			; two tiles a turn
	jr	nc,17$
	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#DIM_PAGE
	ld	h,a
	outd
	outd
	ld	a,3(ix)
	srl	a
17$:	jr	z,fr_r3
	ld	d,a
7$:
	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#DIM_PAGE
	ld	h,a
	outd
	outd
	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#DIM_PAGE
	ld	h,a
	outd
	outd
	dec	d
	jr	nz,7$
fr_r3:	ld	a,4(ix)
	srl	a			; two tiles a turn
	jr	nc,8$
	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	outd
	outd
	ld	a,4(ix)
	srl	a
8$:	jr	z,fr_r2
	ld	d,a
9$:	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	outd
	outd
	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	outd
	outd
	dec	d
	jr	nz,9$
fr_r2:	ld	a,5(ix)
	srl	a			; two tiles a turn
	jr	nc,20$
	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#DIM_PAGE
	ld	h,a
	outd
	outd
	ld	a,5(ix)
	srl	a
20$:	jr	z,fr_r1
	ld	d,a
10$:
	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#DIM_PAGE
	ld	h,a
	outd
	outd
	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#DIM_PAGE
	ld	h,a
	outd
	outd
	dec	d
	jr	nz,10$
fr_r1:	ld	a,6(ix)
	srl	a			; two tiles a turn
	jr	nc,21$
	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#OUTER_PAGE
	ld	h,a
	outd
	outd
	ld	a,6(ix)
	srl	a
21$:	jr	z,fr_r0
	ld	d,a
11$:
	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#OUTER_PAGE
	ld	h,a
	outd
	outd
	pop	hl
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,#OUTER_PAGE
	ld	h,a
	outd
	outd
	dec	d
	jr	nz,11$
fr_r0:	ld	a,7(ix)
	or	a
	jp	m,fr_end
	pop	hl			; a half tile: its right byte
	ld	a,l
	add	a,e
	ld	l,a
	ld	a,h
	add	a,7(ix)
	ld	h,a
	outd
fr_end:	ld	sp,(save_sp)
	ei
fr_lz:	ld	a,#0			; black bytes on the left
	or	a
	jr	z,14$
	ld	d,a
	xor	a
12$:	dec	b
	out	(c),a
	dec	d
	jr	nz,12$
14$:	ld	l,c
fr_spr:	ld	h,#0			; the page of the slots in each row
	ld	a,(hl)
	or	a
	call	nz,spr_row
fr_next:
	ld	de,#SEG
	add	ix,de
	ld	hl,#fr_s + 1
	inc	(hl)
	ld	a,(fr_fy + 1)
	add	a,#2
	cp	#16
	jr	c,13$
	ld	hl,(fr_cache + 1)
	ld	de,#CACHE_COLS * 2
	add	hl,de
	ld	(fr_cache + 1),hl
	ld	a,#1
13$:	ld	(fr_fy + 1),a
	ld	hl,#fr_n + 1
	dec	(hl)
fr_n:	ld	a,#0			; the count lives here
fr_loop:
	jp	nz,fr_row		; or fr_same
	ret
fr_empty:
	ld	a,(fr_s + 1)
	ld	l,a
	ld	a,(fr_chi + 1)
	ld	h,a
	ld	(hl),#1			; the first column past the last
	inc	h
	ld	(hl),#0
	jp	fr_next
fb_next:
fb_step:
	ld	de,#0			; SEG when IX walks a table
	add	ix,de
	ld	hl,#fb_s
	inc	(hl)
	ld	a,(fb_fy2)
	add	a,#2
	and	#14
	ld	(fb_fy2),a
	jr	nz,3$
	ld	hl,(fb_cache)
	ld	de,#CACHE_COLS * 2
	add	hl,de
	ld	(fb_cache),hl
3$:	ld	hl,#fb_n
	dec	(hl)
fb_loop:
	jp	nz,fb_row		; or ff_row
	ret
fb_empty:
	ld	a,(fb_s)
	ld	l,a
	ld	a,(cur_hi)
	ld	h,a
	ld	(hl),#1			; the first column past the last
	inc	h
	ld	(hl),#0
	jp	fb_next

; Puts m, in A, into seg_math.
patch_m:
	ld	(fb_m1 + 1),a
	ld	(fb_m2 + 1),a
	ld	(fb_m3 + 1),a
	ld	(fb_m4 + 1),a
	ret

; The runs of a row into 1(IX) .. 8(IX), from E = first column + bx0 + 64,
; D = last column + bx0 + 64, B = the dim half width less one, C = the
; full one, and m patched into seg_math.
seg_entry:
	ld	a,e
	ld	(sg_first),a
	ld	a,d
	ld	(sg_last),a
	srl	e			; T0
	srl	d
	inc	d			; T5
	call	seg_math
	; The cache byte of the right tile: 2 * (CACHE_USED - 1 - (T5 - 1 - 32)).
	ld	a,#2 * (CACHE_USED + 32)
	sub	d
	sub	d
	ld	8(ix),a
	; A half tile on the right: the last column is the left byte.
	ld	1(ix),#0xff
	ld	a,(sg_last)
	rra
	jr	c,2$
	push	ix
	pop	hl
	inc	hl
	ld	de,#seg_pages
	ld	b,#5
1$:	inc	hl
	ld	a,(hl)
	or	a
	jr	nz,11$
	inc	de
	djnz	1$
	jr	2$			; cannot be: there is a tile
11$:	dec	(hl)
	ld	a,(de)
	ld	1(ix),a
2$:	; A half tile on the left: the first column is the right byte.
	ld	7(ix),#0xff
	ld	a,(sg_first)
	rra
	ret	nc
	push	ix
	pop	hl
	ld	de,#7
	add	hl,de
	ld	de,#seg_pages + 4
	ld	b,#5
3$:	dec	hl
	ld	a,(hl)
	or	a
	jr	nz,4$
	dec	de
	djnz	3$
	ret
4$:	dec	(hl)
	ld	a,(de)
	ld	7(ix),a
	ret

; The ring pages of runs 2 .. 6.
seg_pages:
	.db	OUTER_PAGE, DIM_PAGE, 0, DIM_PAGE, OUTER_PAGE

; The run lengths of a row into 6(IX) (the left) .. 2(IX), from E = T0,
; D = T5 (one past the last tile), B = the dim half width less one, C =
; the full one. The ring boundaries are kept between T0 and T5. Keeps D, E.
seg_math:
	; T1: the first of the dim ring.
fb_m1:	ld	a,#0
	sub	b
	srl	a
	cp	e
	jr	nc,3$
	ld	a,e
3$:	cp	d
	jr	c,4$
	ld	a,d
4$:	ld	h,a
	sub	e
	ld	6(ix),a
	; T2: the first of the full light.
fb_m2:	ld	a,#0
	sub	c
	srl	a
	cp	h
	jr	nc,5$
	ld	a,h
5$:	cp	d
	jr	c,6$
	ld	a,d
6$:	ld	l,a
	sub	h
	ld	5(ix),a
	; T3: one past the full light.
fb_m3:	ld	a,#0
	add	a,c
	srl	a
	inc	a
	cp	l
	jr	nc,7$
	ld	a,l
7$:	cp	d
	jr	c,8$
	ld	a,d
8$:	ld	h,a
	sub	l
	ld	4(ix),a
	; T4: one past the dim ring.
fb_m4:	ld	a,#0
	add	a,b
	srl	a
	inc	a
	cp	h
	jr	nc,9$
	ld	a,h
9$:	cp	d
	jr	c,10$
	ld	a,d
10$:	ld	l,a
	sub	h
	ld	3(ix),a
	ld	a,d
	sub	l
	ld	2(ix),a
	ret

; The tables of runs for m = 88 and 89, from shape_tab.
make_segs:
	ld	a,#M_LOW
	ld	ix,#seg88
	call	ms_table
	ld	a,#M_LOW + 1
	ld	ix,#seg89
	; fall through
ms_table:
	ld	(fb_m),a
	call	patch_m
	ld	hl,#shape_tab
	ld	a,(win_ry)
	add	a,a
	inc	a
	ld	b,a
1$:	push	bc
	ld	d,(hl)			; outer
	inc	hl
	ld	b,(hl)			; dim
	inc	hl
	ld	c,(hl)			; full
	inc	hl
	push	hl
	ld	0(ix),d
	bit	7,d
	jr	nz,2$
	ld	a,(fb_m)
	sub	d
	ld	e,a			; m - outer
	ld	a,(fb_m)
	add	a,d
	ld	d,a			; m + outer
	call	seg_entry
2$:	ld	de,#SEG
	add	ix,de
	pop	hl
	pop	bc
	djnz	1$
	ret

; Writes black where the last frame was lit and this one is not, in the
; rows lit in the last frame.
erase_old:
	ld	a,(prev_bot)
	ld	hl,#prev_top
	sub	(hl)
	ret	c			; nothing was lit
	inc	a
	ld	b,a
	ld	c,(hl)			; screen row
eo_row:
	push	bc
	ld	a,(prev_hi)
	ld	h,a
	ld	l,c
	ld	d,(hl)			; old first
	inc	h
	ld	e,(hl)			; old last
	ld	a,e
	cp	d
	jr	c,eo_next		; nothing was lit in this row
	; The new span, when the row is lit now.
	ld	a,(cur_top)
	ld	b,a
	ld	a,c
	sub	b
	jr	c,eo_all
	ld	b,a
	ld	a,(cur_n)
	cp	b
	jr	z,eo_all
	jr	c,eo_all
	ld	a,(cur_hi)
	ld	h,a
	ld	a,(hl)			; L is still the row
	inc	h
	ld	l,(hl)			; L = new last
	ld	h,a			; H = new first
	ld	a,l
	cp	h
	jr	c,eo_all		; nothing lit now
	; Left part: old first .. min(old last, new first - 1).
	ld	a,h
	or	a
	jr	z,eo_right
	dec	a
	cp	e
	jr	c,2$
	ld	a,e
2$:	cp	d
	jr	c,eo_right
	push	hl
	push	de
	ld	e,a
	call	erase_span
	pop	de
	pop	hl
eo_right:
	; Right part: max(old first, new last + 1) .. old last.
	ld	a,l
	cp	#127
	jr	z,eo_next
	inc	a
	cp	d
	jr	nc,3$
	ld	a,d
3$:	ld	d,a
	ld	a,e
	cp	d
	jr	c,eo_next
eo_all:
	call	erase_span
eo_next:
	pop	bc
	inc	c
	dec	b
	jp	nz,eo_row
	ret

; Puts back what lies under columns D .. E of screen row C when the light
; leaves them: black, or the picture of the lightning while it fades.
; Keeps C.
erase_span:
	ld	a,(flash_on)
	or	a
	jp	nz,flash_span
black_span:
	ld	hl,#zeros + RUN_BYTES - 1
	; fall through

; Writes columns D .. E of screen row C from HL, the byte of column E,
; backwards: one OUTD a byte, at most 64. Keeps C, D, E.
out_span:
	ld	a,e
	sub	d
	inc	a
	add	a,a
	neg
	add	a,#0x80			; the run ends at byte 80h of its page
	ld	(os_jp + 1),a
	ld	a,e
	add	a,#0x81			; B = 80h + last column + 1
	ld	b,a
os_jp:	jp	0			; into the run; its RET returns

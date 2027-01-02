; SPDX-License-Identifier: Apache-2.0
;
; The tiles of the world: what kind of tile lies at a place, and the few
; tiles that change during the game (cracked walls that break, floors that
; crumble, stones that are taken, the gate that opens).

	.module tiles
	.hd64
	.include "world.inc"

	.globl	_chunk_map
	.globl	_tmpl_tiles
	.globl	_tile_flags
	.globl	_theme_map
	.globl	room_index
	.globl	gate_open

	.globl	tile_at
	.globl	tile_flags_at
	.globl	theme_at
	.globl	mod_add
	.globl	mods_clear
	.globl	tile_row_fetch
	.globl	mods_gen

MODS = 32			; changed tiles remembered at once

	.area	_DATA
; Changed tiles: x, y (words). A free entry has x = FFFFh.
mods:		.ds	MODS * 4
mod_next:	.ds	1
mods_gen:	.ds	1		; changes whenever a tile changes
trf_left:	.ds	1
trf_kind:	.ds	1
trf_n:		.ds	1		; tiles of this chunk in the run
trf_tx:		.ds	2
trf_ty:		.ds	2

	.area	_CODE

; The kind of the tile at tile column HL, tile row DE, in A.
; Outside the world there is rock. Keeps HL and DE; uses BC.
tile_at:
	ld	a,h
	or	d
	and	#0xfe
	jr	nz,ta_rock		; a coordinate above 511
	push	hl
	push	de
	; The place within the template: (ty & 7) * 4 + (tx & 7) / 2.
	ld	a,e
	and	#7
	add	a,a
	add	a,a
	ld	c,a
	ld	a,l
	and	#7
	rra				; carry: the odd column
	push	af
	add	a,c
	ld	c,a			; C = byte within the template
	; The chunk: cy = ty >> 3, cx = tx >> 3, index = cy * 64 + cx.
	ld	a,l
	and	#0xf8
	or	h
	rrca
	rrca
	rrca
	ld	b,a			; B = cx
	ld	a,e
	and	#0xf8
	or	d
	rrca
	rrca
	rrca				; A = cy
	rrca
	rrca				; A = cy >> 2 | (cy & 3) << 6
	ld	h,a
	and	#0xc0
	or	b
	ld	l,a
	ld	a,h
	and	#0x0f
	ld	h,a
	ld	de,#_chunk_map
	add	hl,de
	ld	l,(hl)			; the template
	ld	h,#0
	add	hl,hl
	add	hl,hl
	add	hl,hl
	add	hl,hl
	add	hl,hl			; * 32
	ld	b,#0
	add	hl,bc
	ld	de,#_tmpl_tiles
	add	hl,de
	ld	a,(hl)
	pop	bc			; the odd column, in the carry of C
	bit	0,c
	jr	z,ta_even
	rrca
	rrca
	rrca
	rrca
ta_even:
	and	#0x0f
	pop	de
	pop	hl
	cp	#T_BREAK
	ret	c			; the kinds below never change
	; fall through

; The kind A, T_BREAK or above, of the tile at HL, DE as it is now: cracked
; walls, crumbling floors, stones and the gate may be gone, and then there
; is open air. Keeps HL and DE; uses BC.
kind_now:
	cp	#T_STONE
	jr	z,kn_stone
	cp	#T_GATE
	jr	z,kn_gate
	cp	#T_BREAK
	jr	z,1$
	cp	#T_CRUMBLE
	ret	nz
1$:	push	af
	call	mod_find
	jr	nz,2$
	pop	af
	xor	a			; T_AIR
	ret
2$:	pop	af
	ret
kn_gate:
	ld	a,(gate_open)
	or	a
	ld	a,#T_GATE
	ret	z
	xor	a
	ret
kn_stone:
	push	hl
	call	room_index
	bit	6,(hl)
	pop	hl
	ld	a,#T_STONE
	ret	z
	xor	a
	ret
ta_rock:
	ld	a,#T_ROCK
	ret

; The flags of the tile at HL, DE (the TF_ bits) in A, its kind in C.
tile_flags_at:
	call	tile_at
	push	hl
	ld	c,a
	ld	hl,#_tile_flags
	add	a,l
	ld	l,a
	jr	nc,1$
	inc	h
1$:	ld	a,(hl)
	pop	hl
	ret

; The theme of the tile at HL, DE in A: the theme map has a byte for each
; chunk row and group of 64 tile columns.
theme_at:
	push	hl
	push	de
	; index = (ty >> 3) * 8 + (tx >> 6)
	ld	a,e
	and	#0xf8
	or	d
	rrca
	rrca
	rrca				; cy
	add	a,a
	add	a,a
	add	a,a			; cy * 8 (at most 504, so keep the carry)
	ld	e,a
	ld	a,#0
	adc	a,#0
	ld	d,a
	ld	a,l
	rlca
	rlca
	and	#3
	ld	c,a
	ld	a,h
	add	a,a
	add	a,a
	or	c			; tx >> 6
	add	a,e
	ld	e,a
	jr	nc,1$
	inc	d
1$:	ld	hl,#_theme_map
	add	hl,de
	ld	a,(hl)
	pop	de
	pop	hl
	ret

; Finds the tile HL, DE among the changed tiles: Z set when it is there.
; Keeps HL and DE.
mod_find:
	push	hl
	push	de
	push	bc
	ex	de,hl			; DE = x, HL = y
	ld	b,h
	ld	c,l			; BC = y
	ld	hl,#mods
	ld	a,#MODS
mf_loop:
	push	af
	ld	a,(hl)
	cp	e
	jr	nz,mf_next
	inc	hl
	ld	a,(hl)
	dec	hl
	cp	d
	jr	nz,mf_next
	inc	hl
	inc	hl
	ld	a,(hl)
	dec	hl
	dec	hl
	cp	c
	jr	nz,mf_next
	inc	hl
	inc	hl
	inc	hl
	ld	a,(hl)
	cp	b
	jr	z,mf_found
	dec	hl
	dec	hl
	dec	hl
mf_next:
	inc	hl
	inc	hl
	inc	hl
	inc	hl
	pop	af
	dec	a
	jr	nz,mf_loop
	or	#1			; not found: NZ
	pop	bc
	pop	de
	pop	hl
	ret
mf_found:
	pop	af
	xor	a			; Z
	pop	bc
	pop	de
	pop	hl
	ret

; Remembers that the tile HL, DE is gone. The oldest change is forgotten
; when the table is full: that tile grows back.
mod_add:
	push	hl
	push	de
	push	bc
	ld	a,(mod_next)
	ld	c,a
	inc	a
	cp	#MODS
	jr	c,1$
	xor	a
1$:	ld	(mod_next),a
	ld	a,(mods_gen)
	inc	a
	ld	(mods_gen),a
	push	hl
	ld	l,c
	ld	h,#0
	add	hl,hl
	add	hl,hl
	ld	bc,#mods
	add	hl,bc
	pop	bc			; BC = x
	ld	(hl),c
	inc	hl
	ld	(hl),b
	inc	hl
	ld	(hl),e
	inc	hl
	ld	(hl),d
	pop	bc
	pop	de
	pop	hl
	ret

; Forgets every change.
mods_clear:
	ld	hl,#mods
	ld	b,#MODS * 4
1$:	ld	(hl),#0xff
	inc	hl
	djnz	1$
	xor	a
	ld	(mod_next),a
	ret

; Puts the kinds of B tiles of row DE, from column HL on, at IX, one byte
; each. Much faster than tile_at for each, as a run of tiles shares the
; row of a template: two tiles a byte, the even one in the low half.
; Keeps DE.
tile_row_fetch:
	ld	a,d
	and	#0xfe
	jp	nz,trf_rock_all		; below the world
	ld	(trf_ty),de
	ld	(trf_tx),hl
	ld	a,b
	ld	(trf_left),a
	push	ix
	pop	de			; DE = where the kinds go
trf_chunk:
	ld	hl,(trf_tx)
	ld	a,h
	and	#0xfe
	jp	nz,trf_rock_rest	; right of the world
	; The tiles in this chunk: min(left, 8 - (tx & 7)).
	ld	a,l
	and	#7
	ld	c,a
	ld	a,#8
	sub	c
	ld	b,a
	ld	a,(trf_left)
	cp	b
	jr	nc,1$
	ld	b,a
1$:	ld	a,b
	ld	(trf_n),a
	push	de
	push	bc
	; The template row: _tmpl_tiles + template * 32 + (ty & 7) * 4.
	ld	de,(trf_ty)
	ld	a,l
	and	#0xf8
	or	h
	rrca
	rrca
	rrca
	ld	c,a			; cx
	ld	a,e
	and	#0xf8
	or	d
	rrca
	rrca
	rrca				; cy
	rrca
	rrca				; cy >> 2 | (cy & 3) << 6
	ld	b,a
	and	#0xc0
	or	c
	ld	c,a
	ld	a,b
	and	#0x0f
	ld	b,a
	ld	hl,#_chunk_map
	add	hl,bc
	ld	l,(hl)
	ld	h,#0
	add	hl,hl
	add	hl,hl
	add	hl,hl
	add	hl,hl
	add	hl,hl
	ld	a,e
	and	#7
	add	a,a
	add	a,a
	ld	c,a
	ld	b,#0
	add	hl,bc
	ld	bc,#_tmpl_tiles
	add	hl,bc
	pop	bc
	pop	de
	; The byte of the first tile.
	ld	a,c
	srl	a
	add	a,l
	ld	l,a
	jr	nc,2$
	inc	h
2$:	bit	0,c
	jr	nz,trf_odd
trf_even:
	ld	a,(hl)
	and	#0x0f
	cp	#T_BREAK
	jr	nc,trf_m1		; it may be gone
trf_e1:	ld	(de),a
	inc	de
	dec	b
	jr	z,trf_end
trf_odd:
	ld	a,(hl)
	rrca
	rrca
	rrca
	rrca
	and	#0x0f
	inc	hl
	cp	#T_BREAK
	jr	nc,trf_m2
trf_o1:	ld	(de),a
	inc	de
	djnz	trf_even
trf_end:
	; On to the next chunk.
	ld	a,(trf_n)
	ld	c,a
	ld	b,#0
	ld	hl,(trf_tx)
	add	hl,bc
	ld	(trf_tx),hl
	ld	a,(trf_left)
	sub	c
	ld	(trf_left),a
	jp	nz,trf_chunk
	ld	de,(trf_ty)
	ret
trf_m1:
	call	trf_mod
	jr	trf_e1
trf_m2:
	call	trf_mod
	jr	trf_o1

; The tile of kind A, T_BREAK or above, as it is now.
; The tile is number trf_n - B of the chunk. Keeps BC, DE, HL.
trf_mod:
	push	hl
	push	de
	push	bc
	ld	(trf_kind),a
	ld	a,(trf_n)
	sub	b
	ld	c,a
	ld	b,#0
	ld	hl,(trf_tx)
	add	hl,bc
	ld	de,(trf_ty)
	ld	a,(trf_kind)
	call	kind_now
	pop	bc
	pop	de
	pop	hl
	ret

trf_rock_rest:
	ld	a,(trf_left)
	ld	b,a
	ld	a,#T_ROCK
1$:	ld	(de),a
	inc	de
	djnz	1$
	ld	de,(trf_ty)
	ret
trf_rock_all:
	ld	0(ix),#T_ROCK
	inc	ix
	djnz	trf_rock_all
	ret

trf_add_a:
	add	a,l
	ld	l,a
	ret	nc
	inc	h
	ret

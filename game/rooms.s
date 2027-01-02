; SPDX-License-Identifier: Apache-2.0
;
; The rooms: which ones the hero has seen, where its stones are still to be
; taken, which way to go to the nearest one, the gate, and the end.
;
; A room is a chunk of the world. Its number is its row * 32 + its column.

	.module rooms
	.hd64
	.include "world.inc"

	.globl	_room_edges
	.globl	_placed
	.globl	hero_x
	.globl	hero_y
	.globl	tile_at
	.globl	mods_gen
	.globl	countdown
	.globl	glow_dirty
	.globl	sound_stone
	.globl	hero_safe

	.globl	rooms
	.globl	rooms_init
	.globl	rooms_update
	.globl	room_index
	.globl	room_here
	.globl	stones
	.globl	gate_open
	.globl	won

; The bits of a room.
RF_SEEN = 0x80			; the hero was here
RF_TAKEN = 0x40			; its stone is taken
RF_WAY = 0x07			; the way to the nearest stone: a WAY_ number
WAY_LEFT = 1
WAY_RIGHT = 2
WAY_UP = 3
WAY_DOWN = 4
WAY_HERE = 5

ROOMS = ROOM_W * WORLD_CH

	.area	_DATA
stones:		.ds	1		; taken so far
gate_open:	.ds	1
won:		.ds	1		; set when the hero comes to the altar
room_here:	.ds	2		; the address of the hero's room in rooms
q_end:		.ds	2

	.area	_BUFFERS
rooms:		.ds	ROOMS
queue:		.ds	MAX_ROOMS * 2	; room addresses

	.area	_CODE

; Starts a new game: nothing seen, nothing taken.
rooms_init:
	xor	a
	ld	(stones),a
	ld	(gate_open),a
	ld	(won),a
	ld	h,a
	ld	l,a
	ld	(room_here),hl
	ld	hl,#rooms
	ld	de,#rooms + 1
	ld	bc,#ROOMS - 1
	ld	(hl),a
	ldir
	jp	ways_find

; The address in rooms of the room of tile column L, tile row E, in HL.
; Uses A and BC.
room_index:
	ld	a,l
	rrca
	rrca
	rrca
	and	#0x1f
	ld	c,a
	ld	a,e
	and	#0xf8
	ld	l,a
	ld	h,#0
	add	hl,hl
	add	hl,hl			; the chunk row * 32
	ld	b,#rooms >> 8
	ld	a,c
	add	a,#<rooms
	ld	c,a
	jr	nc,1$
	inc	b
1$:	add	hl,bc
	ret

; Once a frame: notes the hero's room, takes a stone, and looks for the end.
rooms_update:
	; The tile under the middle of the hero.
	ld	hl,(hero_y)
	ld	de,#4
	add	hl,de
	call	hl_by_8
	ex	de,hl
	ld	hl,(hero_x)
	inc	hl
	inc	hl
	call	hl_by_8
	push	hl
	push	de
	call	room_index
	ld	de,(room_here)
	or	a
	sbc	hl,de
	add	hl,de
	jr	z,1$
	ld	(room_here),hl
	bit	7,(hl)
	jr	nz,1$
	set	7,(hl)
	ld	a,#1
	ld	(glow_dirty),a		; its torch burns now
1$:	pop	de
	pop	hl
	push	hl
	push	de
	call	tile_at
	pop	de
	pop	hl
	cp	#T_STONE
	jr	z,take
	; The end: past the open gate, beside the altar.
	ld	a,(gate_open)
	or	a
	ret	z
	ld	a,e
	and	#0xf8
	cp	#SURFACE_ROW * 8
	ret	nz
	ld	a,l
	sub	#ALTAR_X - 3
	cp	#8
	ret	nc
	ld	a,#1
	ld	(won),a
	ret

take:
	ld	hl,(room_here)
	set	6,(hl)
	ld	hl,#mods_gen
	inc	(hl)			; its tile is open air now
	ld	a,#1
	ld	(glow_dirty),a
	ld	hl,#25			; lightning strikes in a second
	ld	(countdown),hl
	ld	hl,#stones
	inc	(hl)
	ld	a,(hl)
	cp	#STONES
	jr	c,1$
	ld	a,#1
	ld	(gate_open),a
1$:	call	sound_stone
	call	hero_safe
	; fall through

; Works out the way to the nearest stone from every room, or to the altar
; once the hero has all stones: a search that starts at the stones and goes
; from room to room.
ways_find:
	ld	hl,#rooms
	ld	bc,#ROOMS
1$:	ld	a,(hl)
	and	#~RF_WAY & 0xff
	ld	(hl),a
	inc	hl
	dec	bc
	ld	a,b
	or	c
	jr	nz,1$
	ld	hl,#queue
	ld	(q_end),hl
	; The rooms to go to.
	ld	ix,#_placed
wf_goal:
	ld	a,4(ix)			; the kind
	or	a
	jr	z,wf_search
	ld	c,a
	ld	a,(gate_open)
	or	a
	ld	a,#P_STONE
	jr	z,2$
	ld	a,#P_ALTAR
2$:	cp	c
	jr	nz,wf_next
	ld	l,0(ix)
	ld	e,2(ix)
	call	room_index
	bit	6,(hl)
	jr	nz,wf_next		; taken
	ld	a,#WAY_HERE
	call	wf_push
wf_next:
	ld	de,#6
	add	ix,de
	jr	wf_goal

wf_search:
	ld	ix,#queue
wf_room:
	push	ix
	pop	hl
	ld	de,(q_end)
	or	a
	sbc	hl,de
	ret	z			; the queue is empty
	ld	e,0(ix)
	ld	d,1(ix)
	inc	ix
	inc	ix
	; Its edges.
	ld	hl,#_room_edges
	add	hl,de
	ld	bc,#rooms
	or	a
	sbc	hl,bc
	ld	a,(hl)
	rrca
	jr	nc,1$
	ld	hl,#-1
	ld	c,#WAY_RIGHT
	call	wf_neighbor
1$:	rrca
	jr	nc,2$
	ld	hl,#1
	ld	c,#WAY_LEFT
	call	wf_neighbor
2$:	rrca
	jr	nc,3$
	ld	hl,#-ROOM_W
	ld	c,#WAY_DOWN
	call	wf_neighbor
3$:	rrca
	jr	nc,wf_room
	ld	hl,#ROOM_W
	ld	c,#WAY_UP
	call	wf_neighbor
	jr	wf_room

; The neighbor HL rooms on from room DE, from where the way is C. Keeps A
; and DE.
wf_neighbor:
	push	af
	add	hl,de
	ld	a,(hl)
	and	#RF_WAY
	ld	a,c
	call	z,wf_push
	pop	af
	ret

; Gives the room HL the way A and puts it in the queue. Keeps DE.
wf_push:
	or	(hl)
	ld	(hl),a
	push	de
	ex	de,hl
	ld	hl,(q_end)
	ld	(hl),e
	inc	hl
	ld	(hl),d
	inc	hl
	ld	(q_end),hl
	pop	de
	ret

hl_by_8:
	srl	h
	rr	l
	srl	h
	rr	l
	srl	h
	rr	l
	ret

; SPDX-License-Identifier: Apache-2.0
;
; The start of the program: CP/M loads it at 100h. This file also fixes the
; order of the areas, so the linker lays them out one after the other.

	.module crt0
	.hd64

	.globl	_main
	.globl	s__DATA
	.globl	s__BUFFERS
	.globl	l__BUFFERS

	.area	_HEADER (ABS)
	.org	0x100
	jp	start

	; The order of the areas in memory.
	.area	_CODE
	.area	_DATA
	.area	_BUFFERS

	.area	_CODE
start:
	; The stack sits under the BDOS, whose address CP/M keeps at 0006h.
	ld	hl,(6)
	ld	l,#0
	dec	h
	; Refuse to run when the program and its buffers do not fit.
	push	hl
	ld	hl,#s__BUFFERS
	ld	de,#l__BUFFERS
	add	hl,de
	ex	de,hl
	pop	hl
	or	a
	sbc	hl,de
	jr	c,too_big
	ld	hl,(6)
	ld	l,#0
	ld	sp,hl
	; Variables and buffers start as zeros.
	ld	hl,#s__DATA
	ld	(hl),#0
	ld	d,h
	ld	e,l
	inc	de
	push	hl
	ld	hl,#s__BUFFERS
	ld	bc,#l__BUFFERS
	add	hl,bc
	pop	bc
	or	a
	sbc	hl,bc
	ld	b,h
	ld	c,l
	dec	bc
	ld	h,d
	ld	l,e
	dec	hl
	ldir
	call	_main
	jp	0

too_big:
	ld	c,#9
	ld	de,#msg_memory
	call	5
	jp	0

msg_memory:
	.ascii	"OLUJA needs more memory.$"

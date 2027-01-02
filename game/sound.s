; SPDX-License-Identifier: Apache-2.0
;
; Sounds on the AY sound card: FCh selects a register, F4h writes it.

	.module sound
	.hd64

	.globl	sound_init
	.globl	sound_thunder
	.globl	sound_stone

AY_SEL = 0xfc
AY_DATA = 0xf4

	.area	_CODE

; Writes E to AY register A.
ay_write:
	out	(AY_SEL),a
	ld	a,e
	out	(AY_DATA),a
	ret

; Writes the register, value pairs at HL, up to a register FFh.
ay_list:
	ld	a,(hl)
	cp	#0xff
	ret	z
	inc	hl
	ld	e,(hl)
	inc	hl
	call	ay_write
	jr	ay_list

sound_init:
	ld	hl,#quiet
	jr	ay_list

; A long rumble of noise that fades.
sound_thunder:
	ld	hl,#thunder
	jr	ay_list

; A clear tone that fades: a stone is taken.
sound_stone:
	ld	hl,#chime
	jr	ay_list

quiet:
	.db	7,0x3f, 8,0, 9,0, 10,0, 0xff
chime:
	.db	0,0x50, 1,0, 7,0x3e, 8,0x10, 11,0, 12,0x10, 13,0, 0xff
thunder:
	.db	6,31, 7,0x37, 8,0x10, 11,0, 12,0x40, 13,0, 0xff

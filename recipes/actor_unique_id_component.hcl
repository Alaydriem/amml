entry "ActorUniqueIDComponent.typeId" {
  kind     = "field"
  notes    = "The entt type id of ActorUniqueIDComponent (the FNV-1a hash of the type name `ActorUniqueIDComponent`): 18F957AFh on 6b1c57c1-68a616ef3d913448 (1.26.71.01). The component holds one ActorUniqueID (an int64) at offset 0 and nothing else: the has-component function of this storage (0x1bd7330) indexes the payload page with `[rax+rdx*8]`, 128 per page, and compares that qword with -1; the setter of this storage (0x1bd79f0) writes one qword at that place (`mov [rax+r8*8],rdx`), and the get-or-create function (0x1bd77f0) fills it with one qword when it is -1. The entt registry pointer is at actor+10h and the entity id at actor+18h (Actor.mEntityContext + 8 and + 10h), as for ActorTypeComponent.typeId. Recipe 0 is a view constructor over this storage and others (0x360d160: `mov edx,<id>; call; mov [rsp+..],rax; mov rcx,rdi` for each), offset 18, the immediate of the third `mov edx`; it keeps the type id C67426F3h of the second storage and A795A68Ch of the fourth, the only bytes that tell it from the view constructors over other sets, and it crosses three calls (wildcarded). Recipe 1 is a system constructor that assures a list of storages in a row (0x8c60510): `mov edx,<id>; call; mov [rbp+..],rax; mov rcx,rbx; mov edx,4F6BA419h; call`, offset 0, the immediate of the first `mov edx`; the storage before it is RuntimeIDComponent (FC0DBBB5h) and the next one is ActorTypeComponent, whose type id is kept as the literal that makes it unique. The two recipes are in two functions and share no pattern bytes. Every other displacement, immediate and branch byte is a wildcard. The check is a range over every nonzero 32-bit value. The value does not change while the name stays. The recipes were written on 1.26.71.01 only; no other build was checked."

  recipe {
    step "pattern" {
      bytes      = "BA F3 26 74 C6 E8 ?? ?? ?? ?? 48 89 44 24 ?? 48 89 F9 BA ?? ?? ?? ?? E8 ?? ?? ?? ?? 48 89 44 24 ?? 48 89 F9 BA 8C A6 95 A7 E8"
      offset     = 18
      literal_ok = [
        "1: the type id C67426F3h of the second storage of the view: the view constructors over other component sets have the same code",
        "2: the type id C67426F3h of the second storage of the view: the view constructors over other component sets have the same code",
        "3: the type id C67426F3h of the second storage of the view: the view constructors over other component sets have the same code",
        "4: the type id C67426F3h of the second storage of the view: the view constructors over other component sets have the same code",
        "37: the type id A795A68Ch of the fourth storage of the view: the view constructors over other component sets have the same code",
        "38: the type id A795A68Ch of the fourth storage of the view: the view constructors over other component sets have the same code",
        "39: the type id A795A68Ch of the fourth storage of the view: the view constructors over other component sets have the same code",
        "40: the type id A795A68Ch of the fourth storage of the view: the view constructors over other component sets have the same code",
      ]
    }
    step "operand" {
      index = 1
      kind  = "immediate"
    }
  }

  recipe {
    step "pattern" {
      bytes      = "BA ?? ?? ?? ?? E8 ?? ?? ?? ?? 48 89 45 ?? 48 89 D9 BA 19 A4 6B 4F E8"
      literal_ok = [
        "18: the type id 4F6BA419h of the next storage in the list: the system constructors assure many storages with the same code",
        "19: the type id 4F6BA419h of the next storage in the list: the system constructors assure many storages with the same code",
        "20: the type id 4F6BA419h of the next storage in the list: the system constructors assure many storages with the same code",
        "21: the type id 4F6BA419h of the next storage in the list: the system constructors assure many storages with the same code",
      ]
    }
    step "operand" {
      index = 1
      kind  = "immediate"
    }
  }

  check "range" {
    min = 1
    max = 4294967295
  }
}

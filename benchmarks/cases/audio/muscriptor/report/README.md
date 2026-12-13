# MuScriptor report

In the [flute comparison](model-routes.json), unconditioned `medium-fp16`
produced an instrument unsupported by notation. Some `medium-fp8` notes
lacked instrument assignments. Both variants completed with `flutes` selected.

The [GuitarSet source audit](guitarset-source-audit.json) checks alignment.
Individual audio entries passed ZIP CRC validation. The complete archive's
published checksum was not verified. Correlation alone cannot establish
sample identity.

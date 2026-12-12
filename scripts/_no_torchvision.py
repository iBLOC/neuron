#!/usr/bin/env python3
'''Let transformers work on a machine whose torchvision does not match torch.

WHY
---
On this machine torchvision 0.29.1 is installed against torch 2.11.0, so
`import torchvision` dies while registering the *fake* (Meta) implementations
of the C-backed operators:

    RuntimeError: operator torchvision::nms does not exist

The C extension is what failed to load; the **python** side of torchvision is
fine.  transformers imports torchvision at module import time, so every
reference run (upstream anchors) dies before it can build a processor.

WHAT THIS DOES
-------------
It wraps `torch.library.register_fake` so that a registration for an
operator the broken extension never defined is **skipped instead of fatal**.

    * the real torchvision is imported and used unchanged - the image path
      calls the real `pil_to_tensor`, so the pixels are the real ones;
    * the skipped registrations are the Meta/fake kernels of `nms`/`qnms`,
      which only matter for meta-device tracing - the reference runs never
      trace;
    * torchvision stays **reported as installed** (the distribution metadata
      is untouched), which the upstream processor stack requires: it builds
      a Qwen3-VL *video* sub-processor and that class refuses to construct
      when torchvision is reported missing.

The installed packages, the environment and every other process are
untouched - the patch lives in this process only.  If torchvision imports
cleanly, this module does nothing at all.
'''

from __future__ import annotations

import sys


def allow_broken_torchvision_import():
    """Return True when the patch had to be applied."""
    if 'torchvision' in sys.modules:
        return False
    try:
        import torchvision  # noqa: F401

        return False
    except Exception:
        pass

    import torch.library

    original = torch.library.register_fake

    def safe_register_fake(name, *args, **kwargs):
        # register_fake is a decorator *factory*: the registration happens
        # when the returned decorator is applied => => both steps have to
        # be guarded, otherwise the RuntimeError escapes right there.
        try:
            decorator = original(name, *args, **kwargs)
        except RuntimeError:
            return lambda fn: fn

        def wrapper(fn):
            try:
                return decorator(fn)
            except RuntimeError:
                print(
                    'NOTE: skipped the fake (Meta) registration of ' + str(name) +
                    ' - the operator comes from the C extension that did not'
                    ' load, and nothing here traces on a meta device'
                )
                return fn

        return wrapper

    torch.library.register_fake = safe_register_fake

    import torchvision  # noqa: F401  (must succeed now)

    print(
        'NOTE: torchvision could not be imported cleanly on this machine '
        '(package/torch mismatch); skipped only its fake (Meta) '
        'registrations - the real python code, including pil_to_tensor, '
        'is used unchanged'
    )
    return True


if __name__ == '__main__':
    print('patched:', allow_broken_torchvision_import())
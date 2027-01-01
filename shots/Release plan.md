# Harbour Guide 2.0

The second edition of the walking guide. It adds **six new routes**, clearer maps and a page on tides. The text is *nearly* finished.

## Routes

| Route | Distance | Time | Status |
| :-- | --: | --: | :-- |
| Lighthouse loop | 4.2 km | 1 h 10 | Ready |
| Old quay | 2.8 km | 45 min | Ready |
| Cliff path | 7.5 km | 2 h 20 | Needs photos |

## Before we print

- [x] Check every distance on foot
- [x] Agree the cover
- [ ] Add photos to the cliff path
- [ ] Send the files to the printer

## Building the maps

```python
def label(route):
    """Name a route and its length."""
    km = route["metres"] / 1000
    return f"{route['name']}, {km:.1f} km"
```

> Walk each route at low tide first. The old quay floods twice a day.

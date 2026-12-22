- **Selecting in large 3D panel layouts (roadmap 1.18):** clicking a device in the 3D view
  of a large layout highlights it at once instead of rebuilding the whole view, which took
  seconds with thousands of devices. On graphics cards that
  support instances (OpenGL 3.3, WebGL 2), devices of the same model are sent once and drawn
  many times, which needs less memory for large layouts.

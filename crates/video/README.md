# oag-video

Video containers: the formats the originals wrap a bitstream in (`.PMF`, `.PSS`,
IPUF, Bink, MP4), cut into picture and audio packets. A demuxer only; playing a
bitstream happens elsewhere.

Its only normal workspace dependency is `oag-bytes`.

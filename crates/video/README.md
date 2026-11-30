# oag-video

Video containers: the formats the originals wrap a bitstream in (`.PMF`, `.PSS`,
IPUF, Bink, MP4), cut into picture and audio packets. A demuxer only; playing a
bitstream happens elsewhere.

`chunks` shapes H.264 for a browser's WebCodecs decoder.

Its only normal workspace dependency is `oag-bytes`.

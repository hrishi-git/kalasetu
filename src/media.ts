export const isImage = (path: string) =>
  /\.(png|jpe?g|gif|webp|bmp|tga|exr|hdr|psd|svg|tiff?)$/i.test(path);

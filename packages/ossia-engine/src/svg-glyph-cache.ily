% LilyPond 2.26 caches the font file but searches it again for every glyph.
% Cache standalone paths for this SVG process only. Glyph lists read and
% advance the current text position, so they must always run the original.
#(let* ((backend (resolve-module '(lily output-svg)))
        (lookup (module-ref backend 'cache-font))
        (paths (make-hash-table)))
   (module-set! backend 'cache-font
     (lambda (file size glyph)
       (if (list? glyph)
           (lookup file size glyph)
           (let ((key (list file size glyph)))
             (or (hash-ref paths key)
                 (let ((path (lookup file size glyph)))
                   (hash-set! paths key path)
                   path)))))))

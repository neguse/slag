target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

; Function Attrs: nounwind readnone
declare i32 @dx.op.loadInput.i32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readnone
declare float @dx.op.loadInput.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #1

; Function Attrs: nounwind
declare void @dx.op.storeOutput.i32(i32, i32, i32, i8, i32) #1

define void @vertices() {
  %1 = call i32 @dx.op.loadInput.i32(i32 4, i32 0, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %2 = call i32 @dx.op.loadInput.i32(i32 4, i32 0, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %3 = call i32 @dx.op.loadInput.i32(i32 4, i32 1, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %4 = call i32 @dx.op.loadInput.i32(i32 4, i32 1, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %5 = call i32 @dx.op.loadInput.i32(i32 4, i32 1, i32 0, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %6 = call i32 @dx.op.loadInput.i32(i32 4, i32 1, i32 0, i8 3, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %7 = call i32 @dx.op.loadInput.i32(i32 4, i32 2, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %8 = call i32 @dx.op.loadInput.i32(i32 4, i32 2, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %9 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %10 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %11 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %12 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 3, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %13 = zext i32 %1 to i64
  %14 = zext i32 %2 to i64
  %15 = shl i64 %14, 32
  %16 = or i64 %13, %15
  %17 = zext i32 %3 to i64
  %18 = zext i32 %4 to i64
  %19 = shl i64 %18, 32
  %20 = or i64 %17, %19
  %21 = zext i32 %5 to i64
  %22 = zext i32 %6 to i64
  %23 = shl i64 %22, 32
  %24 = or i64 %21, %23
  %25 = zext i32 %7 to i64
  %26 = zext i32 %8 to i64
  %27 = shl i64 %26, 32
  %28 = or i64 %25, %27
  %29 = lshr i64 %20, 32
  %30 = trunc i64 %20 to i32
  %31 = trunc i64 %29 to i32
  %32 = lshr i64 %24, 32
  %33 = trunc i64 %24 to i32
  %34 = trunc i64 %32 to i32
  %35 = lshr i64 %28, 32
  %36 = trunc i64 %28 to i32
  %37 = trunc i64 %35 to i32
  %38 = lshr i64 %16, 32
  %39 = trunc i64 %16 to i32
  %40 = trunc i64 %38 to i32
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %9)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %10)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %11)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %12)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 1, i32 0, i8 0, i32 %30)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 1, i32 0, i8 1, i32 %31)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 1, i32 0, i8 2, i32 %33)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 1, i32 0, i8 3, i32 %34)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 2, i32 0, i8 0, i32 %36)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 2, i32 0, i8 1, i32 %37)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 2, i32 0, i8 2, i32 %39)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 2, i32 0, i8 3, i32 %40)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 3, i32 0, i8 0, i32 %3)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 3, i32 0, i8 1, i32 %4)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 3, i32 0, i8 2, i32 %5)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 3, i32 0, i8 3, i32 %6)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 4, i32 0, i8 0, i32 %7)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 4, i32 0, i8 1, i32 %8)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 5, i32 0, i8 0, i32 %36)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 5, i32 0, i8 1, i32 %37)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 5, i32 0, i8 2, i32 %30)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 5, i32 0, i8 3, i32 %31)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 6, i32 0, i8 0, i32 %33)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.i32(i32 5, i32 6, i32 0, i8 1, i32 %34)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 7, i32 0, i8 0, float %9)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 7, i32 0, i8 1, float %10)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.viewIdState = !{!4}
!dx.entryPoints = !{!5}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"vs", i32 6, i32 0}
!4 = !{[18 x i32] [i32 16, i32 26, i32 3072, i32 3072, i32 0, i32 0, i32 12587056, i32 12591152, i32 803008, i32 819392, i32 3212032, i32 3277568, i32 0, i32 0, i32 16777217, i32 33554434, i32 4, i32 8]}
!5 = !{void ()* @vertices, !"vertices", !6, null, !27}
!6 = !{!7, !18, null}
!7 = !{!8, !11, !14, !16}
!8 = !{i32 0, !"_SLANG_ATTR", i8 5, i8 0, !9, i8 0, i32 1, i8 4, i32 0, i8 0, !10}
!9 = !{i32 0}
!10 = !{i32 3, i32 3}
!11 = !{i32 1, !"_SLANG_ATTR", i8 5, i8 0, !12, i8 0, i32 1, i8 4, i32 1, i8 0, !13}
!12 = !{i32 1}
!13 = !{i32 3, i32 15}
!14 = !{i32 2, !"_SLANG_ATTR", i8 5, i8 0, !15, i8 0, i32 1, i8 2, i32 2, i8 0, !10}
!15 = !{i32 2}
!16 = !{i32 3, !"_SLANG_ATTR", i8 9, i8 0, !17, i8 0, i32 1, i8 4, i32 3, i8 0, !13}
!17 = !{i32 3}
!18 = !{!19, !20, !21, !22, !23, !24, !25, !26}
!19 = !{i32 0, !"SV_Position", i8 9, i8 3, !9, i8 4, i32 1, i8 4, i32 0, i8 0, !13}
!20 = !{i32 1, !"MANY", i8 5, i8 0, !9, i8 1, i32 1, i8 4, i32 1, i8 0, !13}
!21 = !{i32 2, !"MANY", i8 5, i8 0, !12, i8 1, i32 1, i8 4, i32 2, i8 0, !13}
!22 = !{i32 3, !"LINES", i8 5, i8 0, !9, i8 1, i32 1, i8 4, i32 3, i8 0, !13}
!23 = !{i32 4, !"LINES", i8 5, i8 0, !12, i8 1, i32 1, i8 2, i32 4, i8 0, !10}
!24 = !{i32 5, !"LINES", i8 5, i8 0, !15, i8 1, i32 1, i8 4, i32 5, i8 0, !13}
!25 = !{i32 6, !"LINES", i8 5, i8 0, !17, i8 1, i32 1, i8 2, i32 4, i8 2, !10}
!26 = !{i32 7, !"AFTER", i8 9, i8 0, !9, i8 2, i32 1, i8 2, i32 6, i8 0, !10}
!27 = !{i32 0, i64 1048576}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

; Function Attrs: nounwind readnone
declare float @dx.op.loadInput.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.loadInput.i32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #1

define void @pixels() {
  %1 = call i32 @dx.op.loadInput.i32(i32 4, i32 1, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %2 = call i32 @dx.op.loadInput.i32(i32 4, i32 1, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %3 = call i32 @dx.op.loadInput.i32(i32 4, i32 2, i32 0, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %4 = call i32 @dx.op.loadInput.i32(i32 4, i32 2, i32 0, i8 3, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %5 = call i32 @dx.op.loadInput.i32(i32 4, i32 6, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %6 = call i32 @dx.op.loadInput.i32(i32 4, i32 6, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %7 = call float @dx.op.loadInput.f32(i32 4, i32 7, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %8 = call float @dx.op.loadInput.f32(i32 4, i32 7, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %9 = zext i32 %1 to i64
  %10 = zext i32 %2 to i64
  %11 = shl i64 %10, 32
  %12 = or i64 %9, %11
  %13 = zext i32 %3 to i64
  %14 = zext i32 %4 to i64
  %15 = shl i64 %14, 32
  %16 = or i64 %13, %15
  %17 = zext i32 %5 to i64
  %18 = zext i32 %6 to i64
  %19 = shl i64 %18, 32
  %20 = or i64 %17, %19
  %21 = add i64 %16, %12
  %22 = sitofp i64 %21 to float
  %23 = uitofp i64 %20 to float
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %7)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %8)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %22)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %23)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.viewIdState = !{!4}
!dx.entryPoints = !{!5}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"ps", i32 6, i32 0}
!4 = !{[28 x i32] [i32 26, i32 4, i32 0, i32 0, i32 0, i32 0, i32 4, i32 4, i32 0, i32 0, i32 0, i32 0, i32 4, i32 4, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 8, i32 8, i32 0, i32 0, i32 0, i32 0, i32 1, i32 2]}
!5 = !{void ()* @pixels, !"pixels", !6, null, !25}
!6 = !{!7, !22, null}
!7 = !{!8, !10, !12, !15, !16, !17, !19, !21}
!8 = !{i32 0, !"SV_Position", i8 9, i8 3, !9, i8 4, i32 1, i8 4, i32 0, i8 0, null}
!9 = !{i32 0}
!10 = !{i32 1, !"MANY", i8 5, i8 0, !9, i8 1, i32 1, i8 4, i32 1, i8 0, !11}
!11 = !{i32 3, i32 3}
!12 = !{i32 2, !"MANY", i8 5, i8 0, !13, i8 1, i32 1, i8 4, i32 2, i8 0, !14}
!13 = !{i32 1}
!14 = !{i32 3, i32 12}
!15 = !{i32 3, !"LINES", i8 5, i8 0, !9, i8 1, i32 1, i8 4, i32 3, i8 0, null}
!16 = !{i32 4, !"LINES", i8 5, i8 0, !13, i8 1, i32 1, i8 2, i32 4, i8 0, null}
!17 = !{i32 5, !"LINES", i8 5, i8 0, !18, i8 1, i32 1, i8 4, i32 5, i8 0, null}
!18 = !{i32 2}
!19 = !{i32 6, !"LINES", i8 5, i8 0, !20, i8 1, i32 1, i8 2, i32 4, i8 2, !11}
!20 = !{i32 3}
!21 = !{i32 7, !"AFTER", i8 9, i8 0, !9, i8 2, i32 1, i8 2, i32 6, i8 0, !11}
!22 = !{!23}
!23 = !{i32 0, !"SV_Target", i8 9, i8 16, !9, i8 0, i32 1, i8 4, i32 0, i8 0, !24}
!24 = !{i32 3, i32 15}
!25 = !{i32 0, i64 1048576}

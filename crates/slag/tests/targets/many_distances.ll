target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%globalParams = type { [20 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.f32 = type { float, float, float, float }

; Function Attrs: nounwind readnone
declare float @dx.op.loadInput.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32, %dx.types.Handle, i32) #1

; Function Attrs: nounwind readnone
declare float @dx.op.dot4.f32(i32, float, float, float, float, float, float, float, float) #0

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #2

define void @cuts() {
  %1 = alloca [5 x float], align 4
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %4 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %5 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %6 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 3, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  br label %7

; <label>:7                                       ; preds = %21, %0
  %8 = phi i32 [ 0, %0 ], [ %29, %21 ]
  %9 = icmp slt i32 %8, 5
  br i1 %9, label %21, label %10

; <label>:10                                      ; preds = %7
  %11 = getelementptr [5 x float], [5 x float]* %1, i32 0, i32 0
  %12 = load float, float* %11, align 4
  %13 = getelementptr [5 x float], [5 x float]* %1, i32 0, i32 1
  %14 = load float, float* %13, align 4
  %15 = getelementptr [5 x float], [5 x float]* %1, i32 0, i32 2
  %16 = load float, float* %15, align 4
  %17 = getelementptr [5 x float], [5 x float]* %1, i32 0, i32 3
  %18 = load float, float* %17, align 4
  %19 = getelementptr [5 x float], [5 x float]* %1, i32 0, i32 4
  %20 = load float, float* %19, align 4
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %3)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %4)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %5)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %6)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 0, float %12)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 0, float %14)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 0, i8 0, float %16)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 0, float %18)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 0, i8 0, float %20)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  ret void

; <label>:21                                      ; preds = %7
  %22 = call %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32 59, %dx.types.Handle %2, i32 %8)  ; CBufferLoadLegacy(handle,regIndex)
  %23 = extractvalue %dx.types.CBufRet.f32 %22, 0
  %24 = extractvalue %dx.types.CBufRet.f32 %22, 1
  %25 = extractvalue %dx.types.CBufRet.f32 %22, 2
  %26 = extractvalue %dx.types.CBufRet.f32 %22, 3
  %27 = call float @dx.op.dot4.f32(i32 56, float %3, float %4, float %5, float %6, float %23, float %24, float %25, float %26)  ; Dot4(ax,ay,az,aw,bx,by,bz,bw)
  %28 = getelementptr [5 x float], [5 x float]* %1, i32 0, i32 %8
  store float %27, float* %28, align 4
  %29 = add i32 %8, 1
  br label %7
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.viewIdState = !{!7}
!dx.entryPoints = !{!8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"vs", i32 6, i32 0}
!4 = !{null, null, !5, null}
!5 = !{!6}
!6 = !{i32 0, %globalParams* undef, !"globalParams", i32 0, i32 0, i32 1, i32 80, null}
!7 = !{[6 x i32] [i32 4, i32 9, i32 497, i32 498, i32 500, i32 504]}
!8 = !{void ()* @cuts, !"cuts", !9, !4, null}
!9 = !{!10, !14, null}
!10 = !{!11}
!11 = !{i32 0, !"POSITION", i8 9, i8 0, !12, i8 0, i32 1, i8 4, i32 0, i8 0, !13}
!12 = !{i32 0}
!13 = !{i32 3, i32 15}
!14 = !{!15, !16, !18, !20, !22, !24}
!15 = !{i32 0, !"SV_Position", i8 9, i8 3, !12, i8 4, i32 1, i8 4, i32 0, i8 0, !13}
!16 = !{i32 1, !"SV_ClipDistance", i8 9, i8 6, !12, i8 2, i32 1, i8 1, i32 1, i8 0, !17}
!17 = !{i32 3, i32 1}
!18 = !{i32 2, !"SV_ClipDistance", i8 9, i8 6, !19, i8 2, i32 1, i8 1, i32 1, i8 1, !17}
!19 = !{i32 1}
!20 = !{i32 3, !"SV_ClipDistance", i8 9, i8 6, !21, i8 2, i32 1, i8 1, i32 1, i8 2, !17}
!21 = !{i32 2}
!22 = !{i32 4, !"SV_ClipDistance", i8 9, i8 6, !23, i8 2, i32 1, i8 1, i32 1, i8 3, !17}
!23 = !{i32 3}
!24 = !{i32 5, !"SV_ClipDistance", i8 9, i8 6, !25, i8 2, i32 1, i8 1, i32 2, i8 0, !17}
!25 = !{i32 4}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%globalParams = type { [20 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.f32 = type { float, float, float, float }

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadIdInGroup.i32(i32, i32) #0

; Function Attrs: nounwind
declare void @dx.op.setMeshOutputCounts(i32, i32, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #2

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32, %dx.types.Handle, i32) #2

; Function Attrs: nounwind
declare void @dx.op.storeVertexOutput.f32(i32, i32, i32, i8, float, i32) #1

; Function Attrs: nounwind readnone
declare float @dx.op.dot4.f32(i32, float, float, float, float, float, float, float, float) #0

; Function Attrs: nounwind
declare void @dx.op.emitIndices(i32, i32, i32, i32, i32) #1

define void @builds() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call i32 @dx.op.threadIdInGroup.i32(i32 95, i32 0)  ; ThreadIdInGroup(component)
  call void @dx.op.setMeshOutputCounts(i32 168, i32 3, i32 1)  ; SetMeshOutputCounts(numVertices,numPrimitives)
  %3 = call %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32 59, %dx.types.Handle %1, i32 %2)  ; CBufferLoadLegacy(handle,regIndex)
  %4 = extractvalue %dx.types.CBufRet.f32 %3, 0
  %5 = extractvalue %dx.types.CBufRet.f32 %3, 1
  %6 = extractvalue %dx.types.CBufRet.f32 %3, 2
  %7 = extractvalue %dx.types.CBufRet.f32 %3, 3
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 0, float %4, i32 %2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 1, float %5, i32 %2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 2, float %6, i32 %2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 3, float %7, i32 %2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  br label %8

; <label>:8                                       ; preds = %25, %0
  %9 = phi i32 [ 0, %0 ], [ %26, %25 ]
  %10 = icmp slt i32 %9, 5
  br i1 %10, label %12, label %11

; <label>:11                                      ; preds = %8
  call void @dx.op.emitIndices(i32 169, i32 0, i32 0, i32 1, i32 2)  ; EmitIndices(PrimitiveIndex,VertexIndex0,VertexIndex1,VertexIndex2)
  ret void

; <label>:12                                      ; preds = %8
  %13 = call %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32 59, %dx.types.Handle %1, i32 %9)  ; CBufferLoadLegacy(handle,regIndex)
  %14 = extractvalue %dx.types.CBufRet.f32 %13, 0
  %15 = extractvalue %dx.types.CBufRet.f32 %13, 1
  %16 = extractvalue %dx.types.CBufRet.f32 %13, 2
  %17 = extractvalue %dx.types.CBufRet.f32 %13, 3
  %18 = call float @dx.op.dot4.f32(i32 56, float %4, float %5, float %6, float %7, float %14, float %15, float %16, float %17)  ; Dot4(ax,ay,az,aw,bx,by,bz,bw)
  switch i32 %9, label %24 [
    i32 0, label %19
    i32 1, label %20
    i32 2, label %21
    i32 3, label %22
    i32 4, label %23
  ]

; <label>:19                                      ; preds = %12
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 1, i32 0, i8 0, float %18, i32 %2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  br label %25

; <label>:20                                      ; preds = %12
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 0, i8 0, float %18, i32 %2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  br label %25

; <label>:21                                      ; preds = %12
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 0, i8 0, float %18, i32 %2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  br label %25

; <label>:22                                      ; preds = %12
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 4, i32 0, i8 0, float %18, i32 %2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  br label %25

; <label>:23                                      ; preds = %12
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 5, i32 0, i8 0, float %18, i32 %2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  br label %25

; <label>:24                                      ; preds = %12
  br label %25

; <label>:25                                      ; preds = %24, %23, %22, %21, %20, %19
  %26 = add i32 %9, 1
  br label %8
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }
attributes #2 = { nounwind readonly }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.viewIdState = !{!7}
!dx.entryPoints = !{!8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 5}
!2 = !{i32 1, i32 8}
!3 = !{!"ms", i32 6, i32 5}
!4 = !{null, null, !5, null}
!5 = !{!6}
!6 = !{i32 0, %globalParams* undef, !"globalParams", i32 0, i32 0, i32 1, i32 80, null}
!7 = !{[3 x i32] [i32 0, i32 9, i32 0]}
!8 = !{void ()* @builds, !"builds", !9, !4, !24}
!9 = !{null, !10, null}
!10 = !{!11, !14, !16, !18, !20, !22}
!11 = !{i32 0, !"SV_Position", i8 9, i8 3, !12, i8 4, i32 1, i8 4, i32 0, i8 0, !13}
!12 = !{i32 0}
!13 = !{i32 3, i32 15}
!14 = !{i32 1, !"SV_ClipDistance", i8 9, i8 6, !12, i8 2, i32 1, i8 1, i32 1, i8 0, !15}
!15 = !{i32 3, i32 1}
!16 = !{i32 2, !"SV_ClipDistance", i8 9, i8 6, !17, i8 2, i32 1, i8 1, i32 1, i8 1, !15}
!17 = !{i32 1}
!18 = !{i32 3, !"SV_ClipDistance", i8 9, i8 6, !19, i8 2, i32 1, i8 1, i32 1, i8 2, !15}
!19 = !{i32 2}
!20 = !{i32 4, !"SV_ClipDistance", i8 9, i8 6, !21, i8 2, i32 1, i8 1, i32 1, i8 3, !15}
!21 = !{i32 3}
!22 = !{i32 5, !"SV_ClipDistance", i8 9, i8 6, !23, i8 2, i32 1, i8 1, i32 2, i8 0, !15}
!23 = !{i32 4}
!24 = !{i32 9, !25}
!25 = !{!26, i32 3, i32 1, i32 2, i32 0}
!26 = !{i32 3, i32 1, i32 1}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

; Function Attrs: nounwind readnone
declare float @dx.op.loadInput.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.loadInput.i32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #1

define void @colors() {
  %1 = alloca [5 x float], align 4
  %2 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %3 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %4 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %5 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %6 = call float @dx.op.loadInput.f32(i32 4, i32 5, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %7 = call i32 @dx.op.loadInput.i32(i32 4, i32 6, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %8 = getelementptr [5 x float], [5 x float]* %1, i32 0, i32 0
  store float %2, float* %8, align 4
  %9 = getelementptr [5 x float], [5 x float]* %1, i32 0, i32 1
  store float %3, float* %9, align 4
  %10 = getelementptr [5 x float], [5 x float]* %1, i32 0, i32 2
  store float %4, float* %10, align 4
  %11 = getelementptr [5 x float], [5 x float]* %1, i32 0, i32 3
  store float %5, float* %11, align 4
  %12 = getelementptr [5 x float], [5 x float]* %1, i32 0, i32 4
  store float %6, float* %12, align 4
  %13 = getelementptr [5 x float], [5 x float]* %1, i32 0, i32 %7
  %14 = load float, float* %13, align 4
  %15 = fmul fast float %14, %6
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %15)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %15)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %15)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %15)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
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
!4 = !{[15 x i32] [i32 13, i32 4, i32 0, i32 0, i32 0, i32 0, i32 15, i32 15, i32 15, i32 15, i32 15, i32 0, i32 0, i32 0, i32 15]}
!5 = !{void ()* @colors, !"colors", !6, null, null}
!6 = !{!7, !21, null}
!7 = !{!8, !10, !12, !14, !16, !18, !20}
!8 = !{i32 0, !"SV_Position", i8 9, i8 3, !9, i8 4, i32 1, i8 4, i32 0, i8 0, null}
!9 = !{i32 0}
!10 = !{i32 1, !"SV_ClipDistance", i8 9, i8 6, !9, i8 2, i32 1, i8 1, i32 1, i8 0, !11}
!11 = !{i32 3, i32 1}
!12 = !{i32 2, !"SV_ClipDistance", i8 9, i8 6, !13, i8 2, i32 1, i8 1, i32 1, i8 1, !11}
!13 = !{i32 1}
!14 = !{i32 3, !"SV_ClipDistance", i8 9, i8 6, !15, i8 2, i32 1, i8 1, i32 1, i8 2, !11}
!15 = !{i32 2}
!16 = !{i32 4, !"SV_ClipDistance", i8 9, i8 6, !17, i8 2, i32 1, i8 1, i32 1, i8 3, !11}
!17 = !{i32 3}
!18 = !{i32 5, !"SV_ClipDistance", i8 9, i8 6, !19, i8 2, i32 1, i8 1, i32 2, i8 0, !11}
!19 = !{i32 4}
!20 = !{i32 6, !"WHICH", i8 5, i8 0, !9, i8 1, i32 1, i8 1, i32 3, i8 0, !11}
!21 = !{!22}
!22 = !{i32 0, !"SV_Target", i8 9, i8 16, !9, i8 0, i32 1, i8 4, i32 0, i8 0, !23}
!23 = !{i32 3, i32 15}

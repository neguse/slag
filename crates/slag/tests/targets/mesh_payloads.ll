target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.Visible_0 = type { i32, [32 x i32], i32 }

@visible = addrspace(3) global %struct.Visible_0 undef, align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind
declare void @dx.op.dispatchMesh.struct.Visible_0(i32, i32, i32, i32, %struct.Visible_0 addrspace(3)*) #1

define void @sends() {
  %1 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %2 = and i32 %1, 1
  %3 = icmp ne i32 %2, 0
  br i1 %3, label %4, label %8

; <label>:4                                       ; preds = %0
  %5 = getelementptr %struct.Visible_0, %struct.Visible_0 addrspace(3)* @visible, i32 0, i32 0
  %6 = atomicrmw add i32 addrspace(3)* %5, i32 1 seq_cst
  %7 = getelementptr %struct.Visible_0, %struct.Visible_0 addrspace(3)* @visible, i32 0, i32 1, i32 %6
  store i32 %1, i32 addrspace(3)* %7, align 4
  br label %8

; <label>:8                                       ; preds = %4, %0
  %9 = getelementptr %struct.Visible_0, %struct.Visible_0 addrspace(3)* @visible, i32 0, i32 2
  store i32 0, i32 addrspace(3)* %9, align 4
  call void @dx.op.dispatchMesh.struct.Visible_0(i32 173, i32 1, i32 1, i32 1, %struct.Visible_0 addrspace(3)* @visible)  ; DispatchMesh(threadGroupCountX,threadGroupCountY,threadGroupCountZ,payload)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.entryPoints = !{!4}

!0 = !{!"slag"}
!1 = !{i32 1, i32 5}
!2 = !{i32 1, i32 8}
!3 = !{!"as", i32 6, i32 5}
!4 = !{void ()* @sends, !"sends", null, null, !5}
!5 = !{i32 10, !6}
!6 = !{!7, i32 136}
!7 = !{i32 32, i32 1, i32 1}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

@visible.0 = addrspace(3) global i32 undef, align 4
@visible.1 = addrspace(3) global [32 x i32] undef, align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

define void @counts() {
  %1 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %2 = atomicrmw add i32 addrspace(3)* @visible.0, i32 1 seq_cst
  %3 = getelementptr [32 x i32], [32 x i32] addrspace(3)* @visible.1, i32 0, i32 %2
  store i32 %1, i32 addrspace(3)* %3, align 4
  ret void
}

attributes #0 = { nounwind readnone }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.entryPoints = !{!4}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 0}
!4 = !{void ()* @counts, !"counts", null, null, !5}
!5 = !{i32 4, !6}
!6 = !{i32 32, i32 1, i32 1}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.MeshPayload_0 = type { [2 x [6 x float]] }

@turns = addrspace(3) global %struct.MeshPayload_0 undef, align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.flattenedThreadIdInGroup.i32(i32) #0

; Function Attrs: nounwind
declare void @dx.op.dispatchMesh.struct.MeshPayload_0(i32, i32, i32, i32, %struct.MeshPayload_0 addrspace(3)*) #1

define void @turning() {
  %1 = call i32 @dx.op.flattenedThreadIdInGroup.i32(i32 96)  ; FlattenedThreadIdInGroup()
  %2 = uitofp i32 %1 to float
  %3 = fmul fast float 1.000000e+00, %2
  %4 = fmul fast float 2.000000e+00, %2
  %5 = fmul fast float 3.000000e+00, %2
  %6 = fmul fast float 4.000000e+00, %2
  %7 = fmul fast float 5.000000e+00, %2
  %8 = fmul fast float 6.000000e+00, %2
  %9 = getelementptr %struct.MeshPayload_0, %struct.MeshPayload_0 addrspace(3)* @turns, i32 0, i32 0, i32 %1, i32 0
  store float %3, float addrspace(3)* %9, align 4
  %10 = getelementptr %struct.MeshPayload_0, %struct.MeshPayload_0 addrspace(3)* @turns, i32 0, i32 0, i32 %1, i32 1
  store float %4, float addrspace(3)* %10, align 4
  %11 = getelementptr %struct.MeshPayload_0, %struct.MeshPayload_0 addrspace(3)* @turns, i32 0, i32 0, i32 %1, i32 2
  store float %5, float addrspace(3)* %11, align 4
  %12 = getelementptr %struct.MeshPayload_0, %struct.MeshPayload_0 addrspace(3)* @turns, i32 0, i32 0, i32 %1, i32 3
  store float %6, float addrspace(3)* %12, align 4
  %13 = getelementptr %struct.MeshPayload_0, %struct.MeshPayload_0 addrspace(3)* @turns, i32 0, i32 0, i32 %1, i32 4
  store float %7, float addrspace(3)* %13, align 4
  %14 = getelementptr %struct.MeshPayload_0, %struct.MeshPayload_0 addrspace(3)* @turns, i32 0, i32 0, i32 %1, i32 5
  store float %8, float addrspace(3)* %14, align 4
  call void @dx.op.dispatchMesh.struct.MeshPayload_0(i32 173, i32 1, i32 1, i32 1, %struct.MeshPayload_0 addrspace(3)* @turns)  ; DispatchMesh(threadGroupCountX,threadGroupCountY,threadGroupCountZ,payload)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.entryPoints = !{!4}

!0 = !{!"slag"}
!1 = !{i32 1, i32 5}
!2 = !{i32 1, i32 8}
!3 = !{!"as", i32 6, i32 5}
!4 = !{void ()* @turning, !"turning", null, null, !5}
!5 = !{i32 10, !6}
!6 = !{!7, i32 48}
!7 = !{i32 2, i32 1, i32 1}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.MeshPayload_0 = type { [2 x [6 x float]] }

; Function Attrs: nounwind readonly
declare %struct.MeshPayload_0* @dx.op.getMeshPayload.struct.MeshPayload_0(i32) #0

; Function Attrs: nounwind
declare void @dx.op.setMeshOutputCounts(i32, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.storeVertexOutput.f32(i32, i32, i32, i8, float, i32) #1

; Function Attrs: nounwind
declare void @dx.op.emitIndices(i32, i32, i32, i32, i32) #1

define void @takes() {
  %1 = call %struct.MeshPayload_0* @dx.op.getMeshPayload.struct.MeshPayload_0(i32 170)  ; GetMeshPayload()
  call void @dx.op.setMeshOutputCounts(i32 168, i32 3, i32 1)  ; SetMeshOutputCounts(numVertices,numPrimitives)
  br label %2

; <label>:2                                       ; preds = %6, %0
  %3 = phi i32 [ 0, %0 ], [ %15, %6 ]
  %4 = icmp ult i32 %3, 3
  br i1 %4, label %6, label %5

; <label>:5                                       ; preds = %2
  call void @dx.op.emitIndices(i32 169, i32 0, i32 0, i32 1, i32 2)  ; EmitIndices(PrimitiveIndex,VertexIndex0,VertexIndex1,VertexIndex2)
  ret void

; <label>:6                                       ; preds = %2
  %7 = getelementptr %struct.MeshPayload_0, %struct.MeshPayload_0* %1, i32 0, i32 0, i32 1, i32 %3
  %8 = load float, float* %7, align 4
  %9 = getelementptr %struct.MeshPayload_0, %struct.MeshPayload_0* %1, i32 0, i32 0, i32 0, i32 3
  %10 = load float, float* %9, align 4
  %11 = getelementptr %struct.MeshPayload_0, %struct.MeshPayload_0* %1, i32 0, i32 0, i32 0, i32 4
  %12 = load float, float* %11, align 4
  %13 = getelementptr %struct.MeshPayload_0, %struct.MeshPayload_0* %1, i32 0, i32 0, i32 0, i32 5
  %14 = load float, float* %13, align 4
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 0, float %8, i32 %3)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 1, float %10, i32 %3)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 2, float %12, i32 %3)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 3, float %14, i32 %3)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  %15 = add i32 %3, 1
  br label %2
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.viewIdState = !{!4}
!dx.entryPoints = !{!5}

!0 = !{!"slag"}
!1 = !{i32 1, i32 5}
!2 = !{i32 1, i32 8}
!3 = !{!"ms", i32 6, i32 5}
!4 = !{[3 x i32] [i32 0, i32 4, i32 0]}
!5 = !{void ()* @takes, !"takes", !6, null, !11}
!6 = !{null, !7, null}
!7 = !{!8}
!8 = !{i32 0, !"SV_Position", i8 9, i8 3, !9, i8 4, i32 1, i8 4, i32 0, i8 0, !10}
!9 = !{i32 0}
!10 = !{i32 3, i32 15}
!11 = !{i32 9, !12}
!12 = !{!13, i32 3, i32 1, i32 2, i32 48}
!13 = !{i32 1, i32 1, i32 1}
